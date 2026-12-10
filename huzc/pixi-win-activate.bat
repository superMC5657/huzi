@echo off
if not exist "%CONDA_PREFIX%\Library\lib\zstd.dll.lib" (
    if exist "%CONDA_PREFIX%\Library\lib\zstd.lib" (
        copy /Y "%CONDA_PREFIX%\Library\lib\zstd.lib" "%CONDA_PREFIX%\Library\lib\zstd.dll.lib" >nul
    )
)
