# STATUS.md

- **현재 단계**: 플레이어 보호막(Shield) 및 HP 상태 표시 UI·코어 기반 구현 완료 (기본 보호막 0: `SHD 없음 (0/0)` 표기, `maxShield` 설정/부여 시 자동 피해 선차감·게이지·캐릭터 링 작동)
- **검증 상태**: `cargo test` 14/14 통과, `./scripts/build.sh` WASM 빌드 통과, `web/main.js`·`web/renderer.js` 문법 검사 통과, 캐시 버스터 `v=7` 갱신
- **연결 리소스**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (라이브: `https://jinstrongpower.github.io/rust-2d-game/`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (Hero 12종 적용 완료)
  - 기획/계약 문서: `docs/horror_coop_spec.md`
- **다음 할 일**:
  1. 보호막 획득 수단(아이템/스킬) 또는 기본 보호막 수치 적용 여부 결정
  2. Phase 3(`WebSocketTransport` + `?room=` 링크 공유 실시간 2~4인 Co-op) 확장
