# /// script
# requires-python = ">=3.12"
# dependencies = ["pillow==13.0.0", "numpy==2.5.5", "opencv-python-headless==5.1.0.95"]
# ///
"""Build registered deck paint, rear door reveals, per-bay mattes and load cutouts."""

from pathlib import Path
import json
import cv2
import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
FORWARD = HERE.parent / "forward-bay"
OUT = HERE / "plates"
OUT.mkdir(exist_ok=True)


def read(path):
    return np.array(Image.open(path).convert("RGBA"))


master = read(HERE.parent / "master.png")
h, w = master.shape[:2]


def polygon(points):
    mask = np.zeros((h, w), np.uint8)
    cv2.fillPoly(mask, [np.array(points, np.int32)], 255, lineType=cv2.LINE_AA)
    return mask


# Use exterior hardware for registration. None of these anchors change with cargo.
anchors = np.zeros((h, w), np.uint8)
for poly in [
    [(120, 809), (319, 759), (384, 787), (344, 842), (116, 895)],
    [(530, 782), (1319, 373), (1354, 405), (641, 806)],
    [(1021, 215), (1257, 129), (1346, 142), (1308, 222), (1086, 242)],
    [(1303, 236), (1424, 156), (1493, 171), (1499, 242), (1384, 289)],
]:
    anchors |= polygon(poly)
sift = cv2.SIFT_create(nfeatures=5000)


def features(im):
    return sift.detectAndCompute(
        cv2.cvtColor(im[:, :, :3], cv2.COLOR_RGB2GRAY), anchors
    )


key, desc = features(master)


def aligned(path):
    im = read(path)
    points, d = features(im)
    pairs = cv2.BFMatcher().knnMatch(d, desc, k=2)
    good = [m for m, n in pairs if m.distance < 0.76 * n.distance]
    cv2.setRNGSeed(0)
    matrix, kept = cv2.estimateAffinePartial2D(
        np.float32([points[m.queryIdx].pt for m in good]),
        np.float32([key[m.trainIdx].pt for m in good]),
        ransacReprojThreshold=2,
    )
    if matrix is None or kept.sum() < 35:
        raise ValueError(f"Unregistered {path}")
    print(path.name, int(kept.sum()), "fixed hull landmarks")
    return cv2.warpAffine(im, matrix, (w, h))


deck = aligned(HERE / "sources/deck.png")
aft = aligned(HERE / "sources/aft-containers.png")
solo = aligned(HERE / "sources/isolated-aft.png")
mid = aligned(FORWARD / "sources/empty.png")
reel = aligned(FORWARD / "sources/cable-reel.png")
green = aligned(HERE / "sources/greenhouse.png")


def enamel(im, accent):
    r, g, b = im[:, :, :3].astype(float).transpose(2, 0, 1)
    strength = (
        np.minimum((r - b) / (r + 12), (g - b) / (g + 12))
        if accent
        else (np.minimum(g, b) - r) / (np.minimum(g, b) + 12)
    )
    return np.clip((strength - 0.12) / 0.2, 0, 1)


# Bound each mask by its bay. Find the ochre envelope on the fully uncovered
# photo, then fill its interior so the hinges and locking rods travel with it.
bays = [
    (
        "aft-far",
        solo,
        [
            (735, 306),
            (745, 299),
            (916, 223),
            (928, 220),
            (943, 222),
            (1065, 242),
            (1074, 247),
            (1075, 260),
            (1075, 319),
            (892, 416),
            (878, 420),
            (737, 391),
            (734, 385),
        ],
    ),
    (
        "aft-near",
        aft,
        [
            (967, 353),
            (974, 345),
            (1147, 261),
            (1161, 260),
            (1297, 282),
            (1308, 285),
            (1312, 300),
            (1312, 357),
            (1127, 469),
            (1110, 469),
            (968, 438),
        ],
    ),
    (
        "mid-far",
        mid,
        [
            (445, 448),
            (453, 438),
            (467, 433),
            (666, 339),
            (680, 338),
            (813, 361),
            (822, 363),
            (830, 376),
            (830, 423),
            (648, 519),
            (643, 562),
            (622, 570),
            (446, 534),
        ],
    ),
    (
        "mid-near",
        mid,
        [
            (703, 510),
            (710, 500),
            (724, 491),
            (911, 390),
            (925, 389),
            (1069, 418),
            (1080, 422),
            (1088, 437),
            (1088, 507),
            (883, 619),
            (871, 620),
            (702, 586),
        ],
    ),
    (
        "forward",
        master,
        [
            (258, 637),
            (268, 628),
            (281, 624),
            (494, 513),
            (510, 509),
            (666, 538),
            (680, 542),
            (687, 557),
            (687, 635),
            (514, 746),
            (495, 754),
            (470, 748),
            (405, 761),
            (258, 735),
        ],
    ),
]


def box_mask(im, envelope):
    # Door rods are disconnected from ochre paint but belong to the hardware.
    # Keep the face solid and refine only a few pixels along its outer seam.
    mask = polygon(envelope)
    kernel = np.ones((13, 13), np.uint8)
    trim = np.where(mask > 127, cv2.GC_PR_FGD, cv2.GC_PR_BGD).astype(np.uint8)
    trim[cv2.erode(mask, kernel) > 0] = cv2.GC_FGD
    trim[cv2.dilate(mask, kernel) == 0] = cv2.GC_BGD
    cv2.setRNGSeed(0)
    cv2.grabCut(
        im[:, :, :3].copy(),
        trim,
        None,
        np.zeros((1, 65)),
        np.zeros((1, 65)),
        4,
        cv2.GC_INIT_WITH_MASK,
    )
    return cv2.GaussianBlur((trim % 2 * 255).astype(np.uint8), (3, 3), 0.55)


def bounds(mask):
    x, y, bw, bh = cv2.boundingRect(mask)
    return dict(x=x, y=y, width=bw, height=bh)


def crop(pic, name, rect):
    x, y, bw, bh = rect.values()
    Image.fromarray(pic[y : y + bh, x : x + bw]).save(OUT / (name + ".png"))


def rgba(mask):
    return np.repeat(mask[:, :, None], 4, axis=2)


metadata = {"bays": {}, "sprites": {}}
masks = {}
for name, im, env in bays:
    mask = box_mask(im, env)
    # Generated RGB outside the silhouette can contain gold even at zero alpha.
    clean_alpha = np.uint8(
        np.rint(np.clip((im[:, :, 3].astype(float) - 16) / 226, 0, 1) * 255)
    )
    mask = np.minimum(mask, clean_alpha)
    masks[name] = mask
    # A changed station owns its old contact shadow, rails and mount edges.
    # Use a filled envelope so rods that meet the deck never punch a hole.
    contour, _ = cv2.findContours(mask, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
    seat = np.zeros_like(mask)
    cv2.fillConvexPoly(seat, cv2.convexHull(max(contour, key=cv2.contourArea)), 255)
    seat = cv2.GaussianBlur(cv2.dilate(seat, np.ones((31, 31), np.uint8)), (15, 15), 3)
    rect = bounds(seat)
    metadata["bays"][name] = rect
    fields = rgba(mask)
    fields[:, :, 1] = seat
    crop(fields, name + "-mask", rect)

# One continuous photographic floor prevents seams down adjoining tracks.
backing = polygon(
    [
        (381, 517),
        (396, 502),
        (414, 455),
        (422, 439),
        (601, 340),
        (897, 206),
        (943, 208),
        (1005, 221),
        (1043, 229),
        (1100, 254),
        (1161, 248),
        (1325, 268),
        (1340, 346),
        (1300, 377),
        (1102, 497),
        (867, 631),
        (839, 630),
        (682, 593),
        (621, 579),
        (418, 533),
    ]
)
backing = cv2.GaussianBlur(backing, (7, 7), 1.25)
original_alpha = deck[:, :, 3].copy()
deck[:, :, 3] = np.uint8(
    np.rint(np.clip((original_alpha.astype(float) - 12) / 235, 0, 1) * 255)
)
# Interior surfaces are opaque; only normalize generation alpha on the skyline.
deck[:, :, 3] = np.minimum(deck[:, :, 3], master[:, :, 3])
deck[deck[:, :, 3] == 0] = 0


def color_plate(name, im, coverage, rect, accent):
    im = im.copy()
    ownership = enamel(im, accent) * coverage
    # Match the approved enamel on stable faces before fitting the two dyes.
    witness = (
        (ownership > 0.94)
        & (enamel(master, accent) > 0.94)
        & (master[:, :, 3] > 245)
        & (im[:, :, 3] > 245)
    )
    quantiles = np.linspace(0, 1, 65)
    for c in range(3):
        source, idx = np.unique(
            np.quantile(im[:, :, c][witness], quantiles), return_index=True
        )
        target = np.quantile(master[:, :, c][witness], quantiles)[idx]
        fitted = np.interp(im[:, :, c], source, target)
        im[:, :, c] = np.rint(im[:, :, c] * (1 - ownership) + fitted * ownership)
    material = np.zeros_like(im)
    material[:, :, int(accent)] = 255
    material[:, :, 3] = np.rint(ownership * 255)
    crop(im, name, rect)
    crop(material, name + "-materials", rect)


rear = bounds(backing)
metadata["rear"] = rear
crop(rgba(backing), "footprint", rear)
color_plate("deck", deck, 1, rear, False)
for name, im in [("aft-far", solo), ("aft-near", aft)]:
    # A complete photographic face remains available when either neighbor moves.
    owned = masks[name] / 255
    tile = im.copy()
    tile[:, :, 3] = 255
    tile[owned == 0] = 0
    color_plate(name, tile, owned, metadata["bays"][name], True)


# Outline the two physical loads on their source photos, excluding the
# surrounding deck and stock on the other side of their top edges.
def cutout(im, outline, name):
    mask = polygon(outline)
    # Refine the traced boundary against local colors while keeping fixed
    # interior and exterior seeds. Use a narrow band at mechanical edges.
    kernel = np.ones((9, 9), np.uint8)
    inside = cv2.erode(mask, kernel) > 0
    outside = cv2.dilate(mask, kernel) == 0
    trim = np.where(mask > 127, cv2.GC_PR_FGD, cv2.GC_PR_BGD).astype(np.uint8)
    trim[inside] = cv2.GC_FGD
    trim[outside] = cv2.GC_BGD
    cv2.setRNGSeed(0)
    cv2.grabCut(
        im[:, :, :3].copy(),
        trim,
        None,
        np.zeros((1, 65)),
        np.zeros((1, 65)),
        4,
        cv2.GC_INIT_WITH_MASK,
    )
    alpha = cv2.GaussianBlur(((trim % 2) * 255).astype(np.uint8), (3, 3), 0.55)
    out = im.copy()
    out[:, :, 3] = alpha
    out[alpha == 0] = 0
    rect = bounds(alpha)
    metadata["sprites"][name] = rect
    crop(out, name, rect)


cutout(
    reel,
    [
        (293, 712),
        (293, 700),
        (308, 687),
        (313, 646),
        (335, 614),
        (348, 614),
        (351, 585),
        (365, 548),
        (385, 517),
        (403, 501),
        (423, 495),
        (444, 498),
        (469, 508),
        (482, 519),
        (527, 523),
        (578, 532),
        (621, 541),
        (640, 534),
        (661, 533),
        (679, 537),
        (697, 550),
        (711, 569),
        (722, 599),
        (723, 636),
        (735, 672),
        (690, 692),
        (588, 732),
        (562, 745),
        (530, 754),
        (514, 752),
        (517, 741),
        (466, 727),
        (449, 743),
        (396, 727),
        (390, 716),
        (398, 696),
        (358, 691),
        (345, 706),
        (313, 719),
    ],
    "cable-reel",
)
cutout(
    green,
    [
        (302, 742),
        (308, 728),
        (314, 726),
        (317, 703),
        (324, 686),
        (342, 674),
        (548, 563),
        (564, 557),
        (578, 557),
        (592, 562),
        (606, 574),
        (616, 598),
        (618, 622),
        (624, 628),
        (626, 645),
        (615, 653),
        (399, 759),
        (382, 763),
        (363, 755),
        (344, 750),
        (330, 749),
    ],
    "greenhouse",
)
(OUT / "layout.json").write_text(json.dumps(metadata, indent=2) + "\n")
