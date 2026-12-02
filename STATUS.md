# STATUS.md

- **현재 단계**: GitHub(`rust-2d-game-assets/raw/`) + Google Drive(`rust-2d-game-raw/`) 양방향 신규 에셋 체크 및 제로 토큰 스프라이트 시트 자동 변환 파이프라인 구축 완료
- **검증 상태**: `cargo test` 7/7 통과, `pack_sprites.py` GIF 셀프 테스트 통과, `./scripts/check-new-assets.sh` 동작 확인
- **연결 리소스**:
  - 코드(Public): `jinstrongpower/rust-2d-game` (라이브: `https://jinstrongpower.github.io/rust-2d-game/`)
  - 에셋(Private): `jinstrongpower/rust-2d-game-assets` (`raw/<캐릭터>/` 업로드 시 Actions 자동 패킹)
  - Google Drive 원본 폴더: `rust-2d-game-raw` (`hero/`, `monster/`)
- **다음 할 일**:
  1. 휴대폰에서 Drive(`rust-2d-game-raw/hero/`) 또는 GitHub(`raw/hero/`)에 첫 GIF/MP4 업로드 후 자동 변환 확인
  2. 몬스터 AI(추격/공격) 또는 5방향 이동/렌더링 확장
