# STATUS.md

- **현재 단계**: Hero 4방향(상/하/좌/우) 걷기 + 4방향 3타 콤보 공격 모션(13행 `1408x1352` 시트, `정면_걷기` 기준 키 통일) 및 4방향 타격 판정·런지 적용 완료
- **검증 상태**: `cargo test` 8/8 통과, `./scripts/sync-assets.sh` + `./scripts/build.sh` 통과, GitHub Pages 배포 완료
- **연결 리소스**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (라이브: `https://jinstrongpower.github.io/rust-2d-game/`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (Hero 12종 GIF → 13행 스프라이트 시트 푸시 완료)
  - Google Drive 원본 폴더: `rust-2d-game-raw` (`hero/` 12종 적용 완료, `monster/` 대기)
- **다음 할 일**:
  1. `monster/` GIF 업로드 시 동일 파이프라인으로 적용
  2. 몬스터 AI(추격/공격) 또는 전투 연출 고도화
