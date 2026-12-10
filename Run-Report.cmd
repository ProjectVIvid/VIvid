@echo off
rem The newest run's report (fps, stutters, loading, glitch marks): opens it in Notepad.
rem Give a log to report on that one; give two to put a run beside an older one.
cd /d "%~dp0"
python scripts\run-report.py %* > "%TEMP%\victory-run-report.txt" 2>&1
notepad "%TEMP%\victory-run-report.txt"
