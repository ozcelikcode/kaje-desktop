from pathlib import Path
lines = Path("kaje.js").read_text(encoding="utf-8").splitlines()
for idx,line in enumerate(lines,1):
    if 'panel3Lines = panel3Content' in line:
        for i in range(idx-5, idx+5):
            if 1 <= i <= len(lines):
                print(f"{i}: {lines[i-1]}")
        break
