# STATUS.md

- **현재 단계**: 몬스터, 1·2·3타 콤보 모션, 타격감(히트스톱·넉백·화면 흔들림·피격 번쩍임·스파크·데미지 팝업·효과음) 구현 완료 (PR #1)
- **검증 상태**: `cargo test --manifest-path core/Cargo.toml` 6/6 통과 (경고 없음)
- **연결 저장소**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (PR #1: `feat/initial-skeleton`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (PR #1: `docs/asset-guide`)
- **다음 할 일**:
  1. GitHub Settings → Pages → Source를 `GitHub Actions`로 설정 후 두 PR 머지
  2. 휴대폰(`https://jinstrongpower.github.io/rust-2d-game/`)에서 1·2·3타 콤보 및 타격감 테스트
  3. 몬스터 AI(추격/공격) 또는 실제 스프라이트 교체 진행
