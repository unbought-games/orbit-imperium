# /// script
# requires-python = ">=3.12"
# dependencies = ["pillow==13.0.0", "numpy==2.5.5", "opencv-python-headless==5.1.0.95"]
# ///
"""Register the two offline edits and compile only the forward bay in master pixels."""

import json
from pathlib import Path
import cv2
import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
MASTER = np.array(Image.open(HERE.parent / "master.png").convert("RGBA"))
H, W = MASTER.shape[:2]
# Include the forward load's silhouette as well as the floor that supports it.
# End at the inside edge of the bow and side armor so their paint remains stock.
layout = json.loads((HERE / "layout.json").read_text())
mount = layout["mount"]
CROP = (
    mount["x"],
    mount["y"],
    mount["x"] + mount["width"],
    mount["y"] + mount["height"],
)
OUT = HERE / "plates"
OUT.mkdir(exist_ok=True)


def polygon(points):
    mask = np.zeros((H, W), np.uint8)
    cv2.fillPoly(mask, [np.int32(points)], 255, lineType=cv2.LINE_AA)
    return mask


# Use the same immutable fittings for both edits, excluding the entire work area.
anchors = np.where(MASTER[:, :, 3] == 255, 255, 0).astype(np.uint8)
anchors[470:780, 180:855] = 0
sift = cv2.SIFT_create(nfeatures=6000)


def features(im):
    return sift.detectAndCompute(
        cv2.cvtColor(im[:, :, :3], cv2.COLOR_RGB2GRAY), anchors
    )


key, desc = features(MASTER)


def align(im):
    points, descriptors = features(im)
    pairs = cv2.BFMatcher().knnMatch(descriptors, desc, k=2)
    good = [a for a, b in pairs if a.distance < 0.72 * b.distance]
    source = np.float32([points[m.queryIdx].pt for m in good])
    target = np.float32([key[m.trainIdx].pt for m in good])
    cv2.setRNGSeed(0)
    matrix, kept = cv2.estimateAffinePartial2D(source, target, ransacReprojThreshold=2)
    if matrix is None or kept.sum() < 40:
        raise ValueError("Insufficient immutable hull anchors")
    print(f"{int(kept.sum())} registration inliers")
    return cv2.warpAffine(im, matrix, (W, H))


def channels(im):
    r, g, b = im[:, :, :3].astype(float).transpose(2, 0, 1)
    # Copper braiding stays neutral to both dyes. Only actual box faces own gold.
    gold = np.minimum((r - b) / (r + 12), (g - b) / (g + 12))
    teal = (np.minimum(g, b) - r) / (np.minimum(g, b) + 12)
    return [np.clip((v - 0.12) / 0.2, 0, 1) for v in [teal, gold]]


def crop(image, name):
    Image.fromarray(image).crop(CROP).save(OUT / name)


for variant in ["empty", "cable-reel"]:
    edit = align(
        np.array(Image.open(HERE / "sources" / f"{variant}.png").convert("RGBA"))
    )
    opacity = polygon(layout["deck"])
    if variant == "cable-reel":
        opacity = np.maximum(opacity, polygon(layout["reelEnvelope"]))
    opacity = cv2.GaussianBlur(opacity, (5, 5), 0.8)
    teal, gold = channels(edit)
    face_region = np.maximum(
        *[polygon(points) for points in layout["rearContainerFaces"]]
    )
    gold *= face_region / 255
    if variant == "cable-reel":
        # Gate warm edges by pigment and trace the actual curved reel silhouette.
        # This keeps the exposed enamel strip above the windings editable.
        hsv = cv2.cvtColor(edit[:, :, :3], cv2.COLOR_RGB2HSV)
        gold *= np.clip((hsv[:, :, 0].astype(float) * 2 - 23) / 8, 0, 1)
        gold *= 1 - polygon(layout["reelPaintHoldout"]) / 255
    ownership = np.maximum(teal, gold)
    mask = np.zeros_like(edit)
    mask[:, :, 0] = np.where(teal > gold, 255, 0)
    mask[:, :, 1] = 255 - mask[:, :, 0]
    mask[:, :, 3] = np.rint(ownership * 255)
    # Match the color of each plate's paint to the approved finish. Use the
    # corresponding ranks on unchanged pigmented panels outside the mount.
    for weight, pigment in zip([teal, gold], range(2)):
        ref_channels = channels(edit)[pigment]
        fixed = (
            (anchors > 0) & (ref_channels > 0.95) & (channels(MASTER)[pigment] > 0.95)
        )
        quantiles = np.linspace(0, 1, 81)
        for c in range(3):
            src, indices = np.unique(
                np.quantile(edit[:, :, c][fixed], quantiles), return_index=True
            )
            dst = np.quantile(MASTER[:, :, c][fixed], quantiles)[indices]
            corrected = np.interp(edit[:, :, c], src, dst)
            edit[:, :, c] = np.rint(edit[:, :, c] * (1 - weight) + corrected * weight)
    edit[:, :, 3] = opacity
    edit[opacity == 0] = 0
    mask[opacity == 0] = 0
    crop(edit, variant + ".png")
    crop(mask, variant + "-materials.png")
