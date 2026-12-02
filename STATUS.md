# STATUS.md

- **현재 단계**: 좌/우 걷기 쩔뚝거림 수정 완료 — 보행 1사이클 자동 루프 감지 + 8프레임 확장(`0.085s/frame`) + 몸통/발바닥 앵커·스케일 고정 정규화 적용 및 GitHub Pages 배포 완료
- **검증 상태**: `cargo test` 7/7 통과, `walk` 8프레임 높이 `79~82px` / 발바닥 `y=92~94` 안정화 확인
- **연결 리소스**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (라이브: `https://jinstrongpower.github.io/rust-2d-game/`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (`768x672` 8프레임 `hero.png` 푸시 완료)
  - Google Drive 원본 폴더: `rust-2d-game-raw` (`hero/` 6종 적용 완료, `monster/` 대기)
- **다음 할 일**:
  1. `monster/` GIF 업로드 시 동일 파이프라인으로 적용
  2. 몬스터 AI(추격/공격) 또는 전투 연출 고도화
