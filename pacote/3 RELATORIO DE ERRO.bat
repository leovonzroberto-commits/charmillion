@echo off
set "R=%~dp0relatorio.txt"
echo Relatorio do Charmillion > "%R%"
ver >> "%R%"
if exist "%LOCALAPPDATA%\Charmillion\sistema.txt" (type "%LOCALAPPDATA%\Charmillion\sistema.txt" >> "%R%")
if exist "%LOCALAPPDATA%\Charmillion\crash.txt" (type "%LOCALAPPDATA%\Charmillion\crash.txt" >> "%R%") else (echo Nenhum erro registrado. >> "%R%")
if exist "%LOCALAPPDATA%\Charmillion\inicio.txt" (echo Tempo para abrir: >> "%R%" & type "%LOCALAPPDATA%\Charmillion\inicio.txt" >> "%R%")
if exist "%LOCALAPPDATA%\Charmillion\energia.txt" (echo Energia: >> "%R%" & type "%LOCALAPPDATA%\Charmillion\energia.txt" >> "%R%")
notepad "%R%"
