@echo off
robocopy "E:\Tallow" "\\192.168.4.3\docker\tallow" /MIR /NP
echo.
echo EXIT CODE: %ERRORLEVEL%
pause
