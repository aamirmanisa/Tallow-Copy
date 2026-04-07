#!/usr/bin/env bash
#
# Download RapidOCR PP-OCRv4 English models from ModelScope.
# Mirrors referenced by RapidAI/RapidOCR v3.7.0 default_models.yaml.
#
# Models:
#   en_PP-OCRv4_det_infer.onnx          (2.4 MB)  DBNet text detector
#   en_PP-OCRv4_rec_infer.onnx          (7.3 MB)  CRNN text recognizer
#   ch_ppocr_mobile_v2.0_cls_infer.onnx (572 KB)  Angle classifier
#   en_dict.txt                          (190 B)  CTC character dictionary
#
# License: Apache 2.0 (PaddleOCR models, repackaged by RapidAI)
#
set -e

MODELS_DIR="$(dirname "$0")/../models"
mkdir -p "$MODELS_DIR"
cd "$MODELS_DIR"

BASE="https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.7.0/onnx/PP-OCRv4"

echo "Downloading RapidOCR PP-OCRv4 English models from ModelScope..."

curl -sSfL -o en_PP-OCRv4_det_infer.onnx \
    "${BASE}/det/en_PP-OCRv3_det_infer.onnx"

curl -sSfL -o en_PP-OCRv4_rec_infer.onnx \
    "${BASE}/rec/en_PP-OCRv4_rec_infer.onnx"

curl -sSfL -o ch_ppocr_mobile_v2.0_cls_infer.onnx \
    "${BASE}/cls/ch_ppocr_mobile_v2.0_cls_infer.onnx"

curl -sSfL -o en_dict.txt \
    "https://raw.githubusercontent.com/PaddlePaddle/PaddleOCR/release/2.7/ppocr/utils/en_dict.txt"

echo ""
echo "Expected SHA256 (from RapidOCR v3.7.0 manifest):"
echo "  det: ea07c15d38ac40cd69da3c493444ec75b44ff23840553ff8ba102c1219ed39c2"
echo "  rec: e8770c967605983d1570cdf5352041dfb68fa0c21664f49f47b155abd3e0e318"
echo ""
echo "Actual SHA256:"
if command -v sha256sum >/dev/null 2>&1; then
    sha256sum *.onnx en_dict.txt
else
    shasum -a 256 *.onnx en_dict.txt
fi

echo ""
echo "Models downloaded to $MODELS_DIR"
ls -lh "$MODELS_DIR"
