# STATUS.md

- **현재 단계**: 2D 웹 소셜 Co-op 호러/탈출 (Friendslop) 코어 루프 + 동적 어둠/손전등·절차적 호러 사운드 + 방식 A 관리자 실시간 대시보드(`admin.js`) 구현 완료
- **검증 상태**: `cargo test` 10/10 통과(경고 0), `./scripts/build.sh` WASM·`build-flags.json` 빌드 통과, JS 전체 문법 검사 통과
- **연결 리소스**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (라이브: `https://jinstrongpower.github.io/rust-2d-game/`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (Hero 12종 적용 완료)
  - 기획/계약 문서: `docs/horror_coop_spec.md`
- **다음 할 일**:
  1. 관리자 대시보드(`localhost` 또는 `WITH_ADMIN=1`)로 호러 시야·소음·AI·할당량 밸런스 튜닝 후 `config.json` 확정
  2. 커밋/푸시 및 Phase 3(`WebSocketTransport` + `?room=` 링크 공유 실시간 2~4인 Co-op) 확장
