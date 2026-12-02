# STATUS.md

- **현재 단계**: 초기 프로젝트 뼈대, 비공개 에셋 분리, GitHub Pages 자동 배포 구성 완료 (PR #1 오픈 상태)
- **검증 상태**: `cargo test --manifest-path core/Cargo.toml` 6/6 통과, `./scripts/sync-assets.sh` 동작 확인
- **연결 저장소**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (PR #1: `feat/initial-skeleton`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (PR #1: `docs/asset-guide`)
- **다음 할 일**:
  1. GitHub Settings → Pages → Source를 `GitHub Actions`로 설정 후 두 PR 머지
  2. 휴대폰 브라우저(`https://jinstrongpower.github.io/rust-2d-game/`)에서 터치 조작 및 WASM 실행 확인
  3. 다음 기능(적 스폰·충돌 판정·공격 히트박스 또는 실제 스프라이트 교체) 착수
