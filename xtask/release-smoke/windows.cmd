@echo off
setlocal
if "%~1"=="" exit /b 2
set "work=%TEMP%\falcon-smoke-%RANDOM%-%RANDOM%"
mkdir "%work%" || exit /b 1
xcopy /E /I /Q "%~f1\share\kicad\demos\pic_programmer" "%work%\pic_programmer" >nul || goto fail
set "board=%work%\pic_programmer\pic_programmer.kicad_pro"
"%~f1\bin\falcon-app.exe" --smoke "%board%" --smoke-out "%~f1\..\smoke.json" || goto fail
"%~f1\bin\falcon-app.exe" --smoke "%board%" --smoke-first-run --smoke-out "%~f1\..\smoke-first-run.json" || goto fail
rmdir /s /q "%work%"
echo Windows smoke passed
exit /b 0
:fail
echo Windows smoke failed. Inspect "%work%" and the JSON reports.
exit /b 1
