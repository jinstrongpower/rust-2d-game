# STATUS.md

- **현재 단계**: Google Drive `hero/` GIF 6종 패킹·적용 완료, GitHub Pages 배포 워크플로우에 `PRIVATE_ASSETS_TOKEN` 연동(`raw/` 제외, 패킹된 런타임 에셋만 배포) 추가
- **검증 상태**: `cargo test` 7/7 통과, `./scripts/build.sh` 통과(`assets-manifest.json` 2개 런타임 오버라이드: `hero.json`, `hero.png`)
- **연결 리소스**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (라이브: `https://jinstrongpower.github.io/rust-2d-game/`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (`hero.png`, `hero.json` 푸시 완료)
  - Google Drive 원본 폴더: `rust-2d-game-raw` (`hero/` 6종 적용 완료, `monster/` 대기)
- **다음 할 일**:
  1. GitHub `rust-2d-game` Settings > Secrets에 `PRIVATE_ASSETS_TOKEN` 등록 후 Deploy 워크플로우 실행
  2. `monster/` GIF 업로드 시 동일 파이프라인으로 적용
