@echo off
setlocal
where node >nul 2>nul
if errorlevel 1 goto node
node -e "const [a,b]=process.versions.node.split('.').map(Number);process.exit(a>22||(a===22&&b>=18)?0:1)"
if errorlevel 1 goto node
node "%~dp0src\cli.ts" setup
pause
exit /b

:node
echo Busycrab needs Node.js 22.18 or newer: https://nodejs.org
pause
exit /b 1
