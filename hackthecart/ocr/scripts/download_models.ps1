$ErrorActionPreference = "Stop"
$ModelsDir = Join-Path $PSScriptRoot "..\models"
New-Item -ItemType Directory -Force -Path $ModelsDir | Out-Null
Set-Location $ModelsDir

$Base = "https://github.com/RapidAI/RapidOCR/releases/download/v1.3.0"

Write-Host "Downloading RapidOCR PP-OCRv4 English models..."
Invoke-WebRequest -Uri "$Base/en_PP-OCRv4_det_infer.onnx" -OutFile "en_PP-OCRv4_det_infer.onnx"
Invoke-WebRequest -Uri "$Base/en_PP-OCRv4_rec_infer.onnx" -OutFile "en_PP-OCRv4_rec_infer.onnx"
Invoke-WebRequest -Uri "$Base/ch_ppocr_mobile_v2.0_cls_infer.onnx" -OutFile "ch_ppocr_mobile_v2.0_cls_infer.onnx"

Invoke-WebRequest -Uri "https://raw.githubusercontent.com/PaddlePaddle/PaddleOCR/release/2.7/ppocr/utils/en_dict.txt" -OutFile "en_dict.txt"

Write-Host "Models downloaded to $ModelsDir"
Get-ChildItem $ModelsDir
