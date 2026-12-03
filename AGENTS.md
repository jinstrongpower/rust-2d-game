# AGENTS.md — rust-2d-game

이 저장소는 **Rust WASM 코어(Headless) + HTML5 Canvas** 기반의 2D 게임 프로젝트입니다.
모바일·PC 브라우저에서 설치 없이 즉시 실행되며, 추후 동일한 Rust 코어를 실제 멀티플레이 서버 바이너리로 재사용할 수 있도록 설계합니다.

---

## 0. 토큰 효율 최우선 작업 규칙 (최우선)

이 프로젝트의 모든 개발·조사·수정 작업은 **토큰 절감과 컨텍스트 최소화**를 최우선으로 진행합니다.

1. **최소 범위 탐색·읽기 (Targeted Read)**
   - 파일 전체를 무작정 읽지 않고 `rg` 등으로 필요한 심볼·라인만 먼저 찾은 뒤 해당 범위만 부분 읽기한다.
   - `core/target/`, `web/pkg/`, `Cargo.lock`, 바이너리 에셋(`.png`)은 읽지 않는다.
2. **작은 파일 단위 유지 (모듈 분리)**
   - 단일 소스 파일이 **300~400줄**을 넘기기 전에 기능별 모듈(`combat.rs`, `ai.rs` 등)로 분리해 매 수정 시 읽는 토큰을 줄인다.
   - `AGENTS.md`는 핵심 규칙·목차 중심의 1페이지 분량으로 유지하고, 세부 스펙은 `docs/`로 분리해 필요할 때만 점진적 로딩한다.
3. **최소 Diff 수정 & 출력 압축**
   - 파일 전체 덮어쓰기 대신 변경 블록만 최소 범위로 수정(Patch/Diff)한다.
   - 빌드·테스트·Git 출력은 실패/핵심 라인만 확인하고, 사용자 응답도 반복 요약 없이 핵심 결과 위주로 간결하게 작성한다.
4. **문서 중복 금지 (Code as Source of Truth)**
   - 코드에 이미 드러난 구현 세부를 문서에 길게 복제하지 않고, 문서에는 원칙·제약·결정 이유만 남긴다.
   - 요청받지 않은 선행 리팩터링이나 과도한 추상화(조기 ECS 등)를 금지한다.
5. **대화 전환 핸드오프 (`STATUS.md`)**
   - 작업 단위 완료 시 루트의 `STATUS.md`에 현재 상태와 다음 할 일만 **5~10줄 이내**로 덮어써 유지한다. 새 대화 시작 시 긴 히스토리 대신 `STATUS.md`를 먼저 확인한다.
6. **커밋·푸시 후 라이브 URL 필수 첨부 (절대 준수)**
   - 커밋 및 원격 저장소 푸시가 끝나면 항상 응답 맨 마지막에 라이브 URL(`https://jinstrongpower.github.io/rust-2d-game/`)을 붙인다.

---

## 1. 핵심 아키텍처 원칙 (절대 준수)

### 1) 역할 분리 (Headless Core vs Canvas Frontend)
- **`core/` (Rust — WASM & 서버 공용, Headless)**
  - 게임 상태(`GameState`), 이동, 물리/충돌, 판정, AI, 게임플레이용 애니메이션 타이머/프레임 계산, 로컬 더미 서버 로직을 담당합니다.
  - **절대 원칙**: 이미지(PNG), Canvas, DOM, 픽셀 데이터를 절대 직접 다루지 않습니다. 오직 상태와 숫자 ID(`sprite_id`, `anim_id`, `frame_idx`)만 관리합니다.
- **`web/` (HTML5 Canvas — JS/TS 프론트엔드)**
  - 스프라이트 시트 로딩/디코딩, `drawImage()` 렌더링, UI, 모바일 터치 조작, 오디오 재생을 전담합니다.

### 2) 클라이언트 내장 더미 서버 (Transport 추상화)
- 별도 서버 호스팅 없이 독립 실행되도록 클라이언트 내부의 **로컬/인메모리 더미 서버**(`DummyServer`)를 우선 사용합니다.
- 네트워크 통신 계층은 `Transport` 트레잇/인터페이스로 추상화합니다:
  - 개발·싱글/봇전·데모: `LocalDummyTransport` (인메모리, 지연/패킷 드롭 시뮬레이션 지원)
  - 실제 멀티플레이 전환 시: `WebSocketTransport` 어댑터로 교체
- 서버 없이 웹 멀티 탭 테스트가 필요할 경우 `Web Worker` + `BroadcastChannel`을 활용합니다.

### 3) Rust ↔ JS(Canvas) 데이터 전달 (Zero-Copy)
- 매 프레임 JSON 직렬화를 금지합니다(모바일 GC 끊김 방지).
- **WASM 선형 메모리(`Float32Array`) 공유 버퍼**를 통해 Zero-Copy로 렌더 데이터를 전달합니다.
- 기본 엔티티 렌더 레코드 포맷 (엔티티당 `f32` 6개, 필요시 확장):
  ```text
  [sprite_id, anim_id, frame_idx, x, y, flip_x]
  ```
- JS 측은 `new Float32Array(wasm.memory.buffer, ptr, len)`으로 복사 없이 읽어 렌더링 루프를 실행합니다.

### 4) 캐릭터 스프라이트 시트 파이프라인
- **초기 규격**: 고정 그리드 방식(`32x32` 또는 `64x64` 셀, `행(Row) = 동작`, `열(Col) = 프레임`) + 메타데이터 JSON(`web/assets/hero.json`). 규모가 커지면 Aseprite + TexturePacker 아틀라스로 전환합니다.
- **타이밍 제어 기준**:
  - 공격 판정·무적 시간 등 게임플레이에 영향을 주는 동작: Rust 코어가 `anim_id`와 `frame_idx`를 계산합니다.
  - 단순 시각 연출(배경·파티클 등): JS/Canvas 측에서 독립 재생합니다.
- **모바일 Canvas 최적화 필수 사항**:
  - `createImageBitmap()`으로 사전 디코딩하여 프레임 드롭을 방지합니다.
  - 좌우 반전은 별도 이미지 없이 `ctx.scale(-1, 1)`로 처리합니다.
  - 픽셀아트 선명도를 위해 `ctx.imageSmoothingEnabled = false` 및 `window.devicePixelRatio` 보정을 적용합니다.

### 5) 공개 더미 에셋 vs 비공개 실제 에셋 분리 (절대 준수)
- `web/assets/`: 공개 저장소(`rust-2d-game`)에 포함되는 **더미(플레이스홀더) 에셋**만 유지합니다.
- `web/assets-private/`: `.gitignore`로 차단된 **실제 게임 에셋** 폴더이며, 별도 비공개 저장소(`jinstrongpower/rust-2d-game-assets`)와 `./scripts/sync-assets.sh`로 동기화합니다.
- 유료·상용 에셋이나 미공개 아트는 절대 `web/assets/`에 커밋하지 않습니다.
- **제로 토큰 스프라이트 파이프라인**: 새 원본(GIF/MP4/PNG)은 GitHub `rust-2d-game-assets/raw/<캐릭터>/` 또는 Google Drive `rust-2d-game-raw/<캐릭터>/`에 올리며, `./scripts/check-new-assets.sh`로 두 곳의 신규 파일을 자동 체크·변환한다(이미지를 대화창 비전으로 읽지 않음).
- `./scripts/build.sh`가 `web/pkg/assets-manifest.json`을 생성하고, `web/renderer.js`의 `AssetResolver`가 `assets-private/`에 존재하는 파일은 우선 로드하고 없는 파일은 `assets/`(더미)로 자동 폴백합니다.

### 6) 개발 속도 및 코드 스타일
- **단순 구조 우선**: 초기 프로토타입에서는 복잡한 ECS 대신 `struct GameState` + `Vec<Entity>` 구조를 우선 사용합니다.
- **데이터 주도 설계**: 밸런스 수치(속도, 체력, 웨이브)와 맵 데이터는 `web/data/`의 JSON/TOML 등 외부 파일로 분리해 재컴파일 없이 튜닝합니다.
- **Cargo 개발 프로필 최적화**: `core/Cargo.toml`의 `[profile.dev.package."*"] opt-level = 3` 설정을 유지합니다.

---

## 2. 프로젝트 구조

```text
rust-2d-game/
├── AGENTS.md               # 에이전트/개발자용 아키텍처 및 규칙 문서
├── STATUS.md               # 대화 전환용 5~10줄 현재 상태·다음 할 일 요약
├── core/                   # Rust (WASM & 추후 서버 공용, Headless)
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs          # WASM 진입점 + Float32Array 렌더 버퍼 노출
│       ├── game.rs         # 게임 상태, 이동, 충돌, 애니메이션 타이머
│       └── dummy_server.rs # 로컬 더미 서버 (Transport 추상화)
├── web/                    # HTML5 Canvas 프론트엔드 (모바일 터치 포함)
│   ├── index.html
│   ├── main.js             # WASM 로드, 게임 루프, 입력 처리
│   ├── renderer.js         # AssetResolver + 스프라이트 시트 로더 & drawImage 처리
│   ├── data/
│   │   └── config.json     # 데이터 주도 밸런스/월드 설정
│   ├── assets/             # 공개용 더미 스프라이트 시트 (Git 추적)
│   │   ├── hero.png
│   │   └── hero.json
│   └── assets-private/     # 비공개 실제 에셋 (.gitignore, rust-2d-game-assets 동기화)
└── scripts/
    ├── sync-assets.sh      # 비공개 에셋 저장소 clone/pull 자동화
    └── build.sh            # Rust→WASM 빌드 + assets-manifest.json 생성
```

---

## 3. 빌드 및 테스트 명령어

```bash
# 1. Rust Headless 코어 단위 테스트 (네이티브)
cargo test --manifest-path core/Cargo.toml

# 2. (선택) 비공개 실제 에셋 동기화 (권한 있는 환경에서만)
./scripts/sync-assets.sh

# 3. WASM 타겟 빌드 및 web/pkg/ 산출물·에셋 매니페스트 생성
./scripts/build.sh

# 4. 로컬 정적 서버로 실행 (예시)
python3 -m http.server 8080 --directory web
```

---

## 4. 문서 확장 규칙

- 프로젝트 스펙이 커지면 이 파일(`AGENTS.md`)에는 핵심 원칙과 목차만 유지하고, 세부 설계 문서는 `docs/`(예: `docs/sprite_pipeline.md`, `docs/dummy_server.md`, `docs/game_design.md`)로 분리하여 점진적으로 로딩할 수 있도록 관리합니다.
