## AudioLens — ruviform 39d245889dc875c47ccc6efa29f1fe2522fdc0d9 (access: local)

| tuple element | value |
|---|---|
| requested ref | scarecrow173/al392-obs-fixture-provenance |
| expected sha | 8b218fcb393d68b3efe92b23eded3277b61cfa5a |
| resolved sha | 8b218fcb393d68b3efe92b23eded3277b61cfa5a |
| sha match | match |
| status | pass |

| lane | OS | feature | ruviform revision | 結果 | 許容例外 | Rollback |
|---|---|---|---|---|---|---|
| OBS logging oracle (al-cli --test observability) | windows-x86_64 | consumer obs oracle | 39d245889dc875c47ccc6efa29f1fe2522fdc0d9 | pass | - | pin を旧 SHA へ revert |
| OBS non-interference oracle (al-cli --test obs_noninterference) | windows-x86_64 | consumer obs oracle | 39d245889dc875c47ccc6efa29f1fe2522fdc0d9 | pass | - | pin を旧 SHA へ revert |
