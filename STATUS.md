# STATUS.md

- **현재 단계**: 일반 몬스터 10마리 + 체력 10배 중보스 1마리 배치 및 추격·포위(separation) AI(`core/src/ai.rs`) 적용 + 배포 자동 캐시 버스팅 완료
- **검증 상태**: `cargo test` 11/11 통과, `./scripts/build.sh` WASM 빌드 완료
- **연결 리소스**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (라이브: `https://jinstrongpower.github.io/rust-2d-game/`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (Hero 12종 GIF → 13행 스프라이트 시트 푸시 완료)
  - Google Drive 원본 폴더: `rust-2d-game-raw` (`hero/` 12종 정리 완료, `monster/` 대기)
- **다음 할 일**:
  1. `monster/` GIF 업로드 시 동일 파이프라인으로 적용
  2. 몬스터 AI(추격/공격) 또는 전투 연출 고도화
