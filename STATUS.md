# STATUS.md

- **현재 단계**: 캐릭터 중심·캐릭터 크기 반지름(`drawHeight`) 원 내 어둠 영역 모자이크 감지 효과 구현 완료 (4배 확장 맵·짱돌 스턴 포함)
- **검증 상태**: `web/lighting.js`, `web/renderer.js`, `web/main.js` 문법 검사 통과, 캐시 버스터 `v=6` 갱신
- **연결 리소스**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (라이브: `https://jinstrongpower.github.io/rust-2d-game/`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (Hero 12종 적용 완료)
  - 기획/계약 문서: `docs/horror_coop_spec.md`
- **다음 할 일**:
  1. 캐릭터 근접 모자이크 감지·4배 맵·짱돌 스턴 플레이 테스트 후 모자이크 블록 크기/밝기 튜닝
  2. Phase 3(`WebSocketTransport` + `?room=` 링크 공유 실시간 2~4인 Co-op) 확장
