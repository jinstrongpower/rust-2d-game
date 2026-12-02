# rust-2d-game

Rust WASM Headless 코어 + HTML5 Canvas 기반 2D 게임 프로젝트 뼈대입니다.

자세한 아키텍처 원칙과 개발 규칙은 [AGENTS.md](./AGENTS.md)를 참고하세요.

## 구조

- `core/`: Headless Rust 게임 로직, 로컬 더미 서버(`Transport` 추상화), Zero-copy `Float32Array` 렌더 버퍼
- `web/`: HTML5 Canvas 렌더러(`createImageBitmap`, DPR 보정, 픽셀아트 스무딩 비활성화) 및 키보드/모바일 터치 입력
  - `web/assets/`: 공개용 더미 에셋
  - `web/assets-private/`: 비공개 실제 에셋(`.gitignore`, 별도 Private 저장소 `rust-2d-game-assets`에서 동기화)
- `scripts/sync-assets.sh`: 비공개 에셋 저장소 동기화
- `scripts/build.sh`: Rust → WASM 빌드 및 `web/pkg/` 복사·에셋 오버라이드 매니페스트 생성

## 빠른 시작

```bash
# Rust 단위 테스트
cargo test --manifest-path core/Cargo.toml

# (선택) 비공개 실제 에셋 동기화
./scripts/sync-assets.sh

# WASM 빌드 및 에셋 매니페스트 생성 (wasm32-unknown-unknown 타겟 필요)
./scripts/build.sh

# 브라우저 실행용 로컬 정적 서버
python3 -m http.server 8080 --directory web
```
