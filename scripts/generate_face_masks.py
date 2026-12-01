#!/usr/bin/env python3
"""
Generate face masks for the stereogram-renderer face effect.

Outputs TWO mask types:
1. face_silhouette/ - Whole face region (where face DEPTH distorts stereogram)
2. features/        - Eyes + mouth only (where face TEXTURE punches through)

Usage:
    python generate_face_masks.py input_video.mp4 output_dir/

Requirements:
    pip install opencv-python numpy mediapipe
"""

import os
import sys
import cv2
import numpy as np
from pathlib import Path

# Try new MediaPipe API first, fall back to legacy
try:
    import mediapipe as mp
    from mediapipe.tasks import python as mp_tasks
    from mediapipe.tasks.python import vision
    USE_NEW_API = True
except ImportError:
    import mediapipe as mp
    USE_NEW_API = False


def extract_frames(video_path, output_dir):
    """Extract all frames from video."""
    frames_dir = output_dir / "frames"
    frames_dir.mkdir(exist_ok=True)

    cap = cv2.VideoCapture(str(video_path))
    fps = cap.get(cv2.CAP_PROP_FPS)
    frame_count = int(cap.get(cv2.CAP_PROP_FRAME_COUNT))
    width = int(cap.get(cv2.CAP_PROP_FRAME_WIDTH))
    height = int(cap.get(cv2.CAP_PROP_FRAME_HEIGHT))

    print(f"Video: {width}x{height} @ {fps} fps, {frame_count} frames")
    print(f"Extracting frames...")

    frame_idx = 0
    while True:
        ret, frame = cap.read()
        if not ret:
            break

        frame_path = frames_dir / f"frame_{frame_idx:05d}.png"
        cv2.imwrite(str(frame_path), frame)
        frame_idx += 1

        if frame_idx % 30 == 0:
            print(f"  {frame_idx}/{frame_count}")

    cap.release()
    return frames_dir, fps, frame_idx, (width, height)


def download_face_landmarker_model():
    """Download the face landmarker model if not present."""
    import urllib.request
    model_path = Path(__file__).parent / "face_landmarker.task"
    if not model_path.exists():
        print("Downloading face landmarker model...")
        url = "https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task"
        urllib.request.urlretrieve(url, str(model_path))
        print("  Downloaded!")
    return str(model_path)


def create_all_masks(frames_dir, output_dir):
    """Create both face silhouette and feature masks using MediaPipe."""

    silhouette_dir = output_dir / "face_silhouette"
    features_dir = output_dir / "features"
    silhouette_dir.mkdir(exist_ok=True)
    features_dir.mkdir(exist_ok=True)

    # MediaPipe face mesh indices
    # Full face oval/silhouette
    FACE_OVAL = [10, 338, 297, 332, 284, 251, 389, 356, 454, 323, 361, 288,
                 397, 365, 379, 378, 400, 377, 152, 148, 176, 149, 150, 136,
                 172, 58, 132, 93, 234, 127, 162, 21, 54, 103, 67, 109]

    # Left eye region (wider area)
    LEFT_EYE = [33, 7, 163, 144, 145, 153, 154, 155, 133, 173, 157, 158,
                159, 160, 161, 246, 110, 24, 23, 22, 26, 112, 243, 190,
                56, 28, 27, 29, 30, 247]

    # Right eye region (wider area)
    RIGHT_EYE = [362, 382, 381, 380, 374, 373, 390, 249, 263, 466, 388,
                 387, 386, 385, 384, 398, 339, 254, 253, 252, 256, 341,
                 463, 414, 286, 258, 257, 259, 260, 467]

    # Mouth region (lips + opening)
    MOUTH = [61, 146, 91, 181, 84, 17, 314, 405, 321, 375, 291, 409,
             270, 269, 267, 0, 37, 39, 40, 185, 78, 191, 80, 81, 82,
             13, 312, 311, 310, 415, 308, 324, 318, 402, 317, 14, 87,
             178, 88, 95, 61, 185, 40, 39, 37, 0, 267, 269, 270, 409,
             291, 375, 321, 405, 314, 17, 84, 181, 91, 146]

    frame_files = sorted(frames_dir.glob("*.png"))
    print(f"Creating masks for {len(frame_files)} frames...")

    def process_landmarks(landmarks, w, h):
        """Convert landmarks to masks."""
        silhouette_mask = np.zeros((h, w), dtype=np.uint8)
        features_mask = np.zeros((h, w), dtype=np.uint8)

        def get_points(indices):
            pts = []
            for idx in indices:
                if idx < len(landmarks):
                    lm = landmarks[idx]
                    pts.append([int(lm.x * w), int(lm.y * h)])
            return np.array(pts, dtype=np.int32)

        # === FACE SILHOUETTE ===
        face_pts = get_points(FACE_OVAL)
        if len(face_pts) > 2:
            hull = cv2.convexHull(face_pts)
            cv2.fillConvexPoly(silhouette_mask, hull, 255)
            kernel = np.ones((15, 15), np.uint8)
            silhouette_mask = cv2.dilate(silhouette_mask, kernel, iterations=2)
            silhouette_mask = cv2.GaussianBlur(silhouette_mask, (21, 21), 0)

        # === FEATURES (eyes + mouth) ===
        for pts_indices in [LEFT_EYE, RIGHT_EYE, MOUTH]:
            pts = get_points(pts_indices)
            if len(pts) > 2:
                hull = cv2.convexHull(pts)
                cv2.fillConvexPoly(features_mask, hull, 255)

        kernel = np.ones((7, 7), np.uint8)
        features_mask = cv2.dilate(features_mask, kernel, iterations=2)
        features_mask = cv2.GaussianBlur(features_mask, (9, 9), 0)

        return silhouette_mask, features_mask

    if USE_NEW_API:
        # New MediaPipe Tasks API (0.10.8+)
        model_path = download_face_landmarker_model()
        base_options = mp_tasks.BaseOptions(model_asset_path=model_path)
        options = vision.FaceLandmarkerOptions(
            base_options=base_options,
            output_face_blendshapes=False,
            output_facial_transformation_matrixes=False,
            num_faces=1
        )

        with vision.FaceLandmarker.create_from_options(options) as landmarker:
            for frame_idx, frame_file in enumerate(frame_files):
                frame = cv2.imread(str(frame_file))
                h, w = frame.shape[:2]
                rgb_frame = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)

                mp_image = mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb_frame)
                result = landmarker.detect(mp_image)

                if result.face_landmarks:
                    landmarks = result.face_landmarks[0]
                    silhouette_mask, features_mask = process_landmarks(landmarks, w, h)
                else:
                    silhouette_mask = np.zeros((h, w), dtype=np.uint8)
                    features_mask = np.zeros((h, w), dtype=np.uint8)

                sil_path = silhouette_dir / f"mask_{frame_idx:05d}.png"
                feat_path = features_dir / f"mask_{frame_idx:05d}.png"
                cv2.imwrite(str(sil_path), silhouette_mask)
                cv2.imwrite(str(feat_path), features_mask)

                if frame_idx % 30 == 0:
                    print(f"  {frame_idx}/{len(frame_files)}")
    else:
        # Legacy MediaPipe Solutions API
        mp_face_mesh = mp.solutions.face_mesh

        with mp_face_mesh.FaceMesh(
            static_image_mode=True,
            max_num_faces=1,
            refine_landmarks=True,
            min_detection_confidence=0.5
        ) as face_mesh:
            for frame_idx, frame_file in enumerate(frame_files):
                frame = cv2.imread(str(frame_file))
                h, w = frame.shape[:2]
                rgb_frame = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)

                results = face_mesh.process(rgb_frame)

                if results.multi_face_landmarks:
                    landmarks = results.multi_face_landmarks[0].landmark
                    silhouette_mask, features_mask = process_landmarks(landmarks, w, h)
                else:
                    silhouette_mask = np.zeros((h, w), dtype=np.uint8)
                    features_mask = np.zeros((h, w), dtype=np.uint8)

                sil_path = silhouette_dir / f"mask_{frame_idx:05d}.png"
                feat_path = features_dir / f"mask_{frame_idx:05d}.png"
                cv2.imwrite(str(sil_path), silhouette_mask)
                cv2.imwrite(str(feat_path), features_mask)

                if frame_idx % 30 == 0:
                    print(f"  {frame_idx}/{len(frame_files)}")

    return silhouette_dir, features_dir


def masks_to_video(masks_dir, output_path, fps):
    """Combine mask frames into video."""
    mask_files = sorted(masks_dir.glob("*.png"))
    if not mask_files:
        return

    first_mask = cv2.imread(str(mask_files[0]), cv2.IMREAD_GRAYSCALE)
    h, w = first_mask.shape

    fourcc = cv2.VideoWriter_fourcc(*'mp4v')
    out = cv2.VideoWriter(str(output_path), fourcc, fps, (w, h), isColor=False)

    for mask_file in mask_files:
        mask = cv2.imread(str(mask_file), cv2.IMREAD_GRAYSCALE)
        out.write(mask)

    out.release()
    print(f"  Saved: {output_path}")


def create_preview(frames_dir, silhouette_dir, features_dir, output_dir, num_frames=5):
    """Create preview images showing the masks overlaid on frames."""
    preview_dir = output_dir / "preview"
    preview_dir.mkdir(exist_ok=True)

    frame_files = sorted(frames_dir.glob("*.png"))
    sil_files = sorted(silhouette_dir.glob("*.png"))
    feat_files = sorted(features_dir.glob("*.png"))

    # Sample evenly spaced frames
    indices = np.linspace(0, len(frame_files)-1, num_frames, dtype=int)

    for i, idx in enumerate(indices):
        frame = cv2.imread(str(frame_files[idx]))
        silhouette = cv2.imread(str(sil_files[idx]), cv2.IMREAD_GRAYSCALE)
        features = cv2.imread(str(feat_files[idx]), cv2.IMREAD_GRAYSCALE)

        h, w = frame.shape[:2]

        # Create colored overlay
        overlay = frame.copy()

        # Blue tint for face silhouette
        blue_mask = np.zeros_like(frame)
        blue_mask[:, :, 0] = silhouette  # Blue channel
        overlay = cv2.addWeighted(overlay, 0.7, blue_mask, 0.3, 0)

        # Red/yellow for features (eyes/mouth)
        feat_colored = np.zeros_like(frame)
        feat_colored[:, :, 2] = features  # Red
        feat_colored[:, :, 1] = features // 2  # Some green = orange/yellow
        overlay = cv2.addWeighted(overlay, 0.8, feat_colored, 0.5, 0)

        # Create comparison image
        # Top: original, silhouette mask, features mask
        # Bottom: overlay
        sil_3ch = cv2.cvtColor(silhouette, cv2.COLOR_GRAY2BGR)
        feat_3ch = cv2.cvtColor(features, cv2.COLOR_GRAY2BGR)

        top_row = np.hstack([frame, sil_3ch, feat_3ch])
        # Resize overlay to match width
        overlay_wide = cv2.resize(overlay, (w * 3, h))

        preview = np.vstack([top_row, overlay_wide])

        # Add labels
        font = cv2.FONT_HERSHEY_SIMPLEX
        cv2.putText(preview, "Original", (10, 30), font, 1, (255, 255, 255), 2)
        cv2.putText(preview, "Face Silhouette", (w + 10, 30), font, 1, (255, 255, 255), 2)
        cv2.putText(preview, "Features (eyes/mouth)", (w*2 + 10, 30), font, 1, (255, 255, 255), 2)
        cv2.putText(preview, "Combined Preview", (10, h + 30), font, 1, (255, 255, 255), 2)

        preview_path = preview_dir / f"preview_{i:02d}.png"
        cv2.imwrite(str(preview_path), preview)

    print(f"  Saved {num_frames} preview images to {preview_dir}")


def main():
    if len(sys.argv) < 3:
        print("Usage: python generate_face_masks.py <input_video> <output_dir>")
        print()
        print("Generates masks for the stereogram-renderer face effect:")
        print("  - face_silhouette/  : Whole face (for depth distortion)")
        print("  - features/         : Eyes + mouth only (for texture reveal)")
        print()
        print("Example:")
        print("  python generate_face_masks.py face_rgb.mp4 output/")
        sys.exit(1)

    video_path = Path(sys.argv[1])
    output_dir = Path(sys.argv[2])
    output_dir.mkdir(parents=True, exist_ok=True)

    if not video_path.exists():
        print(f"Error: Video not found: {video_path}")
        sys.exit(1)

    print(f"Input:  {video_path}")
    print(f"Output: {output_dir}")
    print()

    # Extract frames
    frames_dir, fps, frame_count, dimensions = extract_frames(video_path, output_dir)

    # Create masks
    print()
    silhouette_dir, features_dir = create_all_masks(frames_dir, output_dir)

    # Create videos
    print()
    print("Creating mask videos...")
    masks_to_video(silhouette_dir, output_dir / "face_silhouette.mp4", fps)
    masks_to_video(features_dir, output_dir / "features.mp4", fps)

    # Create preview
    print()
    print("Creating preview images...")
    create_preview(frames_dir, silhouette_dir, features_dir, output_dir)

    print()
    print("=" * 60)
    print("DONE! Output structure:")
    print("=" * 60)
    print(f"  {output_dir}/")
    print(f"  ├── frames/              # RGB frames")
    print(f"  ├── face_silhouette/     # Whole face mask (depth region)")
    print(f"  ├── face_silhouette.mp4  # ↑ as video")
    print(f"  ├── features/            # Eyes+mouth mask (texture reveal)")
    print(f"  ├── features.mp4         # ↑ as video")
    print(f"  └── preview/             # Preview images")
    print()
    print("To use the masks with stereogram-renderer:")
    print(f"  1. Copy {output_dir}/face_silhouette/ to assets/face/face_silhouette/")
    print("  2. Optional: add matching depth frames as assets/face/depth/depth_00000.png, ...")
    print("     (same frame count; otherwise depth is derived from the silhouettes)")


if __name__ == "__main__":
    main()
