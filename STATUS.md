# STATUS.md

- **현재 단계**: Google Drive `hero/` GIF 6종 패킹·적용 및 읽기 전용 SSH Deploy Key(`PRIVATE_ASSETS_SSH_KEY`) 기반 GitHub Pages 자동 배포 연동 완료(`raw/` 제외, 패킹된 `hero.png`·`hero.json`만 배포)
- **검증 상태**: `cargo test` 7/7 통과, `./scripts/build.sh` 통과, GitHub Pages 배포 실행
- **연결 리소스**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (라이브: `https://jinstrongpower.github.io/rust-2d-game/`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (`hero.png`, `hero.json` 푸시 및 read-only Deploy Key 등록 완료)
  - Google Drive 원본 폴더: `rust-2d-game-raw` (`hero/` 6종 적용 완료, `monster/` 대기)
- **다음 할 일**:
  1. `monster/` GIF 업로드 시 동일 파이프라인으로 적용
  2. 몬스터 AI(추격/공격) 또는 전투 연출 고도화
