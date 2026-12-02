# STATUS.md

- **현재 단계**: Google Drive `hero/` GIF 6종(정면/뒤쪽/왼쪽 걷기 + 정면 1~3타) 크로마키 제거 및 7행 스프라이트 시트(`96x96` 셀, `drawWidth: 72`) 패킹 완료, 방향별 걷기(`walk_up`/`walk_down`) 코어·렌더러 적용
- **검증 상태**: `cargo test` 7/7 통과, `./scripts/sync-assets.sh` 및 `./scripts/build.sh` 통과(`web/assets-private/hero.png`, `hero.json` 오버라이드 확인)
- **연결 리소스**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (라이브: `https://jinstrongpower.github.io/rust-2d-game/`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (`hero.png`, `hero.json` 커밋·푸시 완료)
  - Google Drive 원본 폴더: `rust-2d-game-raw` (`hero/` 6종 적용 완료, `monster/` 대기)
- **다음 할 일**:
  1. `monster/` GIF 업로드 시 동일 파이프라인으로 적용
  2. GitHub Pages 라이브 배포에 비공개 에셋 반영 여부 결정 (`PRIVATE_ASSETS_TOKEN` 시크릿 연동)
