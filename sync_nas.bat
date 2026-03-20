@echo off
REM Tallow NAS Sync -- edit SOURCE and TARGET below
set SOURCE=E:\MyProject
set TARGET=\\NAS_HOSTNAME\share\backup
tallow delta-sync "%SOURCE%" "%TARGET%" --mirror -j 16 --exclude-dir .git
echo.
echo EXIT CODE: %ERRORLEVEL%
pause
