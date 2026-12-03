# STATUS.md

- **현재 단계**: 4배 확장 방·복도 맵(`1280×720`) + 방 크기별 몬스터 차등 스폰 + 방 안 랜덤 배회 AI + 짱돌 줍기/던지기 2초 스턴(지속 근접 피해 제거) 구현 완료
- **검증 상태**: `cargo test` 13/13 통과(경고 0), `./scripts/build.sh` WASM·매니페스트 빌드 통과, `web/*.js` 문법 검사 통과
- **연결 리소스**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (라이브: `https://jinstrongpower.github.io/rust-2d-game/`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (Hero 12종 적용 완료)
  - 기획/계약 문서: `docs/horror_coop_spec.md`
- **다음 할 일**:
  1. 4배 맵·방 크기별 스폰·짱돌 2초 스턴 플레이 테스트 후 밸런스 튜닝 및 커밋/푸시
  2. Phase 3(`WebSocketTransport` + `?room=` 링크 공유 실시간 2~4인 Co-op) 확장
