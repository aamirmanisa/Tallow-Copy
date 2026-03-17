@echo off
robocopy "E:\Nixe" "\\192.168.4.3\docker\nixe" /MIR /NP
echo.
echo EXIT CODE: %ERRORLEVEL%
pause
