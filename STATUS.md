# STATUS.md

- **현재 단계**: 누적 콤보 시스템(`ComboTracker`: 콤보 카운터·랭크 D~S·데미지 배율 최대 2배·유지 게이지·최대 콤보 기록) 구현 및 배포 완료
- **검증 상태**: `cargo test --manifest-path core/Cargo.toml` 7/7 통과 (경고 없음)
- **연결 저장소**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (`main` → GitHub Pages 자동 배포: `https://jinstrongpower.github.io/rust-2d-game/`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets`
- **다음 할 일**:
  1. 휴대폰에서 콤보 카운터·랭크·게이지 및 1·2·3타 타격감 테스트
  2. 몬스터 AI(추격/공격) 또는 실제 스프라이트 교체 진행
