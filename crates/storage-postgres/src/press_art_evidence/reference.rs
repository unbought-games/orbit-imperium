use orbit_application::{AssetStore, StoreError};
use serde::Serialize;
use std::path::Path;

/// Safe to serialize into an art prompt. Load pixels separately and send as image inputs.
#[derive(Clone, Serialize)]
pub struct PressArtReference {
    pub label: String,
    pub provenance: String,
    #[serde(skip)]
    pub(super) source: Source,
}

#[derive(Clone)]
pub(super) enum Source {
    Atlas(String),
    Object {
        key: String,
        sha256: Option<String>,
        bytes: u64,
    },
    Emblem(super::emblem::Emblem),
    PlayerEmblem {
        identity: std::sync::Arc<orbit_application::PlayerIdentity>,
        cosmetics: std::sync::Arc<super::PressArtCosmetics>,
        recipe: orbit_application::InsigniaRecipe,
        grants: Vec<String>,
    },
}

pub struct PressArtImage {
    pub mime_type: &'static str,
    pub bytes: Vec<u8>,
}

impl PressArtReference {
    /// Returns a bounded, metadata-free PNG for the image provider. Asset storage is
    /// optional for self-hosters using atlas/embedded references only.
    pub async fn load(
        &self,
        web_root: &Path,
        assets: Option<&dyn AssetStore>,
    ) -> Result<PressArtImage, StoreError> {
        load_reference(&self.source, web_root, assets).await
    }
}

pub(super) fn emblem_source(
    catalog: &orbit_application::InsigniaCatalog,
    recipe: &orbit_application::InsigniaRecipe,
) -> Option<Source> {
    super::emblem::Emblem::resolve(catalog, recipe).map(Source::Emblem)
}

async fn stored(
    assets: Option<&dyn AssetStore>,
    key: &str,
    limit: u64,
    hash: Option<&str>,
) -> Result<Vec<u8>, StoreError> {
    use sha2::{Digest, Sha256};
    let bytes = assets
        .ok_or(StoreError::NotFound)?
        .read_bounded(key, limit)
        .await
        .map_err(|err| match err {
            orbit_application::AssetError::NotFound => StoreError::NotFound,
            orbit_application::AssetError::Unavailable => StoreError::Unavailable,
        })?;
    if bytes.is_empty()
        || bytes.len() as u64 > limit
        || hash.is_some_and(|expected| hex::encode(Sha256::digest(&bytes)) != expected)
    {
        return Err(StoreError::CorruptData);
    }
    Ok(bytes)
}

fn raster(bytes: Vec<u8>) -> Result<Vec<u8>, StoreError> {
    use std::io::Cursor;
    let mut decoder = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| StoreError::CorruptData)?;
    if !matches!(
        decoder.format(),
        Some(
            image::ImageFormat::Png
                | image::ImageFormat::Jpeg
                | image::ImageFormat::WebP
                | image::ImageFormat::Gif
        )
    ) {
        return Err(StoreError::CorruptData);
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    decoder.limits(limits);
    let mut img = decoder.decode().map_err(|_| StoreError::CorruptData)?;
    if img.width() > 640 || img.height() > 640 {
        img = img.thumbnail(640, 640);
    }
    let mut out = Cursor::new(Vec::new());
    img.to_rgba8()
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|_| StoreError::CorruptData)?;
    Ok(out.into_inner())
}

async fn load_reference(
    source: &Source,
    root: &Path,
    assets: Option<&dyn AssetStore>,
) -> Result<PressArtImage, StoreError> {
    let bytes = match source {
        Source::Emblem(emblem) => render_emblem(emblem.clone(), assets).await?,
        Source::PlayerEmblem {
            identity,
            cosmetics,
            recipe,
            grants,
        } => {
            // Resolve entitlement after the snapshot has closed, outside gameplay connections.
            // Only already named public subjects ever reach the configured profile service.
            let mut catalog = cosmetics.catalog.clone();
            let mut membership = Default::default();
            if cosmetics.policy == orbit_application::CosmeticPolicy::Supporter
                && orbit_application::recipe_access(
                    &catalog,
                    recipe,
                    cosmetics.policy,
                    grants,
                    membership,
                    unbought_auth::now(),
                ) != orbit_application::InsigniaAccess::Available
                && let Some(profiles) = &cosmetics.profiles
            {
                let (evidence, observation) = profiles.resolve((**identity).clone()).await;
                membership = evidence;
                catalog.account_observation = observation;
            }
            let authorized = orbit_application::effective_insignia(
                &catalog,
                recipe,
                cosmetics.policy,
                grants,
                membership,
                unbought_auth::now(),
            );
            let emblem = super::emblem::Emblem::resolve(&catalog, &authorized)
                .ok_or(StoreError::CorruptData)?;
            render_emblem(emblem, assets).await?
        }
        Source::Object { key, sha256, bytes } => {
            let input = stored(assets, key, *bytes, sha256.as_deref()).await?;
            normalize(input).await?
        }
        Source::Atlas(path) => {
            use tokio::io::AsyncReadExt;
            let file = tokio::fs::File::open(root.join(path)).await.map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    StoreError::NotFound
                } else {
                    StoreError::Unavailable
                }
            })?;
            let mut bytes = Vec::new();
            file.take(8 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .await
                .map_err(|_| StoreError::Unavailable)?;
            if bytes.len() > 8 * 1024 * 1024 {
                return Err(StoreError::CorruptData);
            }
            normalize(bytes).await?
        }
    };
    Ok(PressArtImage {
        mime_type: "image/png",
        bytes,
    })
}

async fn normalize(bytes: Vec<u8>) -> Result<Vec<u8>, StoreError> {
    tokio::task::spawn_blocking(move || raster(bytes))
        .await
        .map_err(|_| StoreError::Unavailable)?
}

async fn render_emblem(
    emblem: super::emblem::Emblem,
    assets: Option<&dyn AssetStore>,
) -> Result<Vec<u8>, StoreError> {
    let mut glyphs = Vec::new();
    for (symbol, _) in &emblem.layers {
        let bytes = if let Some((_, _, bytes)) = orbit_application::FREE_INSIGNIAS
            .iter()
            .find(|(id, _, _)| *id == symbol.id)
        {
            bytes.to_vec()
        } else {
            stored(assets, &symbol.key(), 65_536, Some(&symbol.sha256)).await?
        };
        glyphs.push(bytes);
    }
    tokio::task::spawn_blocking(move || emblem.render(glyphs))
        .await
        .map_err(|_| StoreError::Unavailable)?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn reference_png_renders_equipped_shape_background_and_foreground() {
        let recipe = orbit_application::InsigniaRecipe {
            version: 3,
            shape: Some(orbit_application::InsigniaShape::Diamond),
            symbol: "compass".into(),
            foreground: "#f1283e".into(),
            background: "#2371a6".into(),
            ..Default::default()
        };
        let source = emblem_source(&Default::default(), &recipe).unwrap();
        let bytes = load_reference(&source, Path::new("unused"), None)
            .await
            .unwrap()
            .bytes;
        let image = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert_eq!(image.dimensions(), (300, 300));
        assert_eq!(image.get_pixel(0, 0).0[3], 0);
        assert_eq!(image.get_pixel(150, 20).0, [35, 113, 166, 255]);
        assert_eq!(image.get_pixel(150, 150).0, [241, 40, 62, 255]);
    }
    #[tokio::test]
    async fn supporter_emblem_uses_the_named_players_current_public_profile_evidence() {
        use orbit_application::{
            CosmeticPolicy, InsigniaCatalog, InsigniaLayer, InsigniaRecipe, InsigniaShape,
            PlayerId, PlayerIdentity, PlayerKind, PublicCosmeticEvidence,
            PublicCosmeticEvidenceSource, SupporterEvidence,
        };
        use std::sync::Arc;
        struct Access(PlayerId);
        impl PublicCosmeticEvidenceSource for Access {
            fn resolve<'a>(
                &'a self,
                id: PlayerIdentity,
            ) -> std::pin::Pin<
                Box<dyn std::future::Future<Output = PublicCosmeticEvidence> + Send + 'a>,
            > {
                assert_eq!(id.player, self.0);
                Box::pin(async {
                    (
                        SupporterEvidence {
                            known: true,
                            active: true,
                            expires_at: i64::MAX,
                        },
                        None,
                    )
                })
            }
        }
        let player = PlayerId(uuid::Uuid::new_v4());
        let identity = Arc::new(PlayerIdentity {
            player,
            issuer: None,
            subject: None,
            kind: PlayerKind::Human,
            username: "Named pilot".into(),
        });
        let recipe = InsigniaRecipe {
            version: 2,
            shape: Some(InsigniaShape::Circle),
            layers: Some(vec![InsigniaLayer {
                symbol: "forge-starwing".into(),
                color: "#f13149".into(),
            }]),
            background: "#609072".into(),
            ..Default::default()
        };
        for (resolver, wanted) in [
            (None, [21, 43, 64, 255]),
            (
                Some(Arc::new(Access(player)) as Arc<dyn PublicCosmeticEvidenceSource>),
                [96, 144, 114, 255],
            ),
        ] {
            let cosmetics = Arc::new(super::super::PressArtCosmetics {
                catalog: InsigniaCatalog::default(),
                policy: CosmeticPolicy::Supporter,
                profiles: resolver,
            });
            let source = Source::PlayerEmblem {
                identity: identity.clone(),
                cosmetics,
                recipe: recipe.clone(),
                grants: vec![],
            };
            let png = load_reference(&source, Path::new("unused"), None)
                .await
                .unwrap()
                .bytes;
            assert_eq!(
                image::load_from_memory(&png)
                    .unwrap()
                    .to_rgba8()
                    .get_pixel(150, 20)
                    .0,
                wanted
            );
        }
    }
}
