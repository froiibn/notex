# notex 렉서 전환 현황

기준: 2026-11-23, Windows x64. 등록 ID와 원본 소스 단위는 서로 다르다. 한 원본이 여러 언어 변형을 제공할 수 있다.

| 구분 | 기존 전환 | 이번 전환 | 합계 |
| --- | ---: | ---: | ---: |
| 등록 렉서 ID | 76 | 66 | 142 |
| 원본 소스 파일 | 71 | 57 | 128 |

142개 등록 ID의 Rust 전환과 Windows x64 네이티브 비교 검증을 완료했다. 신규 66개는 원본 비교 84,480회와 Rust 요청 경계 안전성 검사 200회를 통과했으며, 기존 검사를 포함한 네이티브 회귀 테스트 160개도 통과했다. 최종 릴리스에서도 실제 편집기 66개 ID의 색칠·수정·실행 취소 198개 결과가 기존 빌드와 일치했다. 앱 회귀 검사 155개, UDL 가져오기·공유 보기·실행 취소·플러그인 ID·재시작과 언어 설정 검사도 통과했다.

원본 출처는 `../lexilla/lexers/`, 구현은 `src/`이다. 목록은 `../lexilla/src/Lexilla.cxx`의 실제 카탈로그 142개 항목과 각 원본 `LexerModule` 선언을 대조했다. 숫자 ID는 `../lexilla/include/SciLexer.h`를 기준으로 한다. C/C++, HTML/XML/PHP, Basic 계열 등은 같은 Rust 모듈에서 여러 ID를 처리한다.

C++에는 기존 플러그인/Scintilla ABI 어댑터, 정적 언어·스타일·속성·키워드 정의, 공용 문서 접근과 커서 기능이 남는다. 카탈로그 검색·스타일 메타데이터 조회·키워드 설명 조합·부분 접기 재시작 정책은 Rust가 처리하며, 기본 렉서 클래스의 수명·가상 함수 연결은 ABI 어댑터가 유지한다. 원본 렉서의 언어별 스캔·접기 알고리즘은 제품 빌드에서 제외되고 Rust 코어가 실행된다. 비교 테스트 빌드에서는 원본을 별도 이름으로 링크해 스타일·접기·줄 상태와 전체/부분/수정 후 결과를 비교한다. 따라서 원본 파일은 검증 기준과 라이선스 출처로 보존한다.

로컬 검증은 Windows x64에서 수행했다. ARM64는 64비트 릴리스 대상이며 x86은 지원·검증하지 않는다.

## 기존 전환 76개 ID

| 등록명 | 숫자 ID | 원본 소스 | Rust 구현 | 검증 상태 |
| --- | ---: | --- | --- | --- |
| `a68k` | 100 | `LexA68k.cxx` | [`a68k_lexer.rs`](src/a68k_lexer.rs) | Windows x64 검증 통과 |
| `ada` | 20 | `LexAda.cxx` | [`ada_lexer.rs`](src/ada_lexer.rs) | Windows x64 검증 통과 |
| `apdl` | 61 | `LexAPDL.cxx` | [`apdl_lexer.rs`](src/apdl_lexer.rs) | Windows x64 검증 통과 |
| `asn1` | 63 | `LexAsn1.cxx` | [`asn1_lexer.rs`](src/asn1_lexer.rs) | Windows x64 검증 통과 |
| `asy` | 85 | `LexASY.cxx` | [`asy_lexer.rs`](src/asy_lexer.rs) | Windows x64 검증 통과 |
| `ave` | 19 | `LexAVE.cxx` | [`ave_lexer.rs`](src/ave_lexer.rs) | Windows x64 검증 통과 |
| `avs` | 104 | `LexAVS.cxx` | [`avs_lexer.rs`](src/avs_lexer.rs) | Windows x64 검증 통과 |
| `batch` | 12 | `LexBatch.cxx` | [`batch_lexer.rs`](src/batch_lexer.rs) | Windows x64 검증 통과 |
| `bib` | 116 | `LexBibTeX.cxx` | [`bibtex_lexer.rs`](src/bibtex_lexer.rs) | Windows x64 검증 통과 |
| `bullant` | 27 | `LexBullant.cxx` | [`bullant_lexer.rs`](src/bullant_lexer.rs) | Windows x64 검증 통과 |
| `caml` | 65 | `LexCaml.cxx` | [`sml_lexer.rs`](src/sml_lexer.rs) | Windows x64 검증 통과 |
| `cil` | 127 | `LexCIL.cxx` | [`cil_lexer.rs`](src/cil_lexer.rs) | Windows x64 검증 통과 |
| `cmake` | 80 | `LexCmake.cxx` | [`cmake_lexer.rs`](src/cmake_lexer.rs) | Windows x64 검증 통과 |
| `conf` | 17 | `LexConf.cxx` | [`conf_lexer.rs`](src/conf_lexer.rs) | Windows x64 검증 통과 |
| `cpp` | 3 | `LexCPP.cxx` | [`cpp_lexer.rs`](src/cpp_lexer.rs) | Windows x64 검증 통과 |
| `cppnocase` | 35 | `LexCPP.cxx` | [`cpp_lexer.rs`](src/cpp_lexer.rs) | Windows x64 검증 통과 |
| `csound` | 74 | `LexCsound.cxx` | [`csound_lexer.rs`](src/csound_lexer.rs) | Windows x64 검증 통과 |
| `diff` | 16 | `LexDiff.cxx` | [`diff_lexer.rs`](src/diff_lexer.rs) | Windows x64 검증 통과 |
| `DMAP` | 112 | `LexDMAP.cxx` | [`dmap_lexer.rs`](src/dmap_lexer.rs) | Windows x64 검증 통과 |
| `DMIS` | 114 | `LexDMIS.cxx` | [`dmis_lexer.rs`](src/dmis_lexer.rs) | Windows x64 검증 통과 |
| `edifact` | 121 | `LexEDIFACT.cxx` | [`edifact_lexer.rs`](src/edifact_lexer.rs) | Windows x64 검증 통과 |
| `eiffel` | 23 | `LexEiffel.cxx` | [`eiffel_lexer.rs`](src/eiffel_lexer.rs) | Windows x64 검증 통과 |
| `eiffelkw` | 24 | `LexEiffel.cxx` | [`eiffel_lexer.rs`](src/eiffel_lexer.rs) | Windows x64 검증 통과 |
| `escript` | 41 | `LexEScript.cxx` | [`escript_lexer.rs`](src/escript_lexer.rs) | Windows x64 검증 통과 |
| `flagship` | 73 | `LexFlagship.cxx` | [`flagship_lexer.rs`](src/flagship_lexer.rs) | Windows x64 검증 통과 |
| `forth` | 52 | `LexForth.cxx` | [`forth_lexer.rs`](src/forth_lexer.rs) | Windows x64 검증 통과 |
| `gap` | 81 | `LexGAP.cxx` | [`gap_lexer.rs`](src/gap_lexer.rs) | Windows x64 검증 통과 |
| `gui4cli` | 58 | `LexGui4Cli.cxx` | [`gui4cli_lexer.rs`](src/gui4cli_lexer.rs) | Windows x64 검증 통과 |
| `hypertext` | 4 | `LexHTML.cxx` | [`html_lexer.rs`](src/html_lexer.rs) | Windows x64 검증 통과 |
| `indent` | 122 | `LexIndent.cxx` | [`plain_lexer.rs`](src/plain_lexer.rs) | Windows x64 검증 통과 |
| `inno` | 76 | `LexInno.cxx` | [`inno_lexer.rs`](src/inno_lexer.rs) | Windows x64 검증 통과 |
| `json` | 120 | `LexJSON.cxx` | [`json_lexer.rs`](src/json_lexer.rs) | Windows x64 검증 통과 |
| `kix` | 57 | `LexKix.cxx` | [`kix_lexer.rs`](src/kix_lexer.rs) | Windows x64 검증 통과 |
| `lisp` | 21 | `LexLisp.cxx` | [`lisp_lexer.rs`](src/lisp_lexer.rs) | Windows x64 검증 통과 |
| `lot` | 47 | `LexMPT.cxx` | [`lot_lexer.rs`](src/lot_lexer.rs) | Windows x64 검증 통과 |
| `lout` | 40 | `LexLout.cxx` | [`lout_lexer.rs`](src/lout_lexer.rs) | Windows x64 검증 통과 |
| `makefile` | 11 | `LexMake.cxx` | [`make_lexer.rs`](src/make_lexer.rs) | Windows x64 검증 통과 |
| `maxima` | 123 | `LexMaxima.cxx` | [`maxima_lexer.rs`](src/maxima_lexer.rs) | Windows x64 검증 통과 |
| `metapost` | 50 | `LexMetapost.cxx` | [`metapost_lexer.rs`](src/metapost_lexer.rs) | Windows x64 검증 통과 |
| `mmixal` | 44 | `LexMMIXAL.cxx` | [`mmixal_lexer.rs`](src/mmixal_lexer.rs) | Windows x64 검증 통과 |
| `mssql` | 55 | `LexMSSQL.cxx` | [`mssql_lexer.rs`](src/mssql_lexer.rs) | Windows x64 검증 통과 |
| `nncrontab` | 26 | `LexCrontab.cxx` | [`crontab_lexer.rs`](src/crontab_lexer.rs) | Windows x64 검증 통과 |
| `null` | 1 | `LexNull.cxx` | [`plain_lexer.rs`](src/plain_lexer.rs) | Windows x64 검증 통과 |
| `opal` | 77 | `LexOpal.cxx` | [`opal_lexer.rs`](src/opal_lexer.rs) | Windows x64 검증 통과 |
| `phpscript` | 69 | `LexHTML.cxx` | [`html_lexer.rs`](src/html_lexer.rs) | Windows x64 검증 통과 |
| `PL/M` | 82 | `LexPLM.cxx` | [`plm_lexer.rs`](src/plm_lexer.rs) | Windows x64 검증 통과 |
| `po` | 90 | `LexPO.cxx` | [`po_lexer.rs`](src/po_lexer.rs) | Windows x64 검증 통과 |
| `pov` | 39 | `LexPOV.cxx` | [`pov_lexer.rs`](src/pov_lexer.rs) | Windows x64 검증 통과 |
| `powershell` | 88 | `LexPowerShell.cxx` | [`powershell_lexer.rs`](src/powershell_lexer.rs) | Windows x64 검증 통과 |
| `props` | 9 | `LexProps.cxx` | [`props_lexer.rs`](src/props_lexer.rs) | Windows x64 검증 통과 |
| `ps` | 42 | `LexPS.cxx` | [`ps_lexer.rs`](src/ps_lexer.rs) | Windows x64 검증 통과 |
| `python` | 2 | `LexPython.cxx` | [`python_lexer.rs`](src/python_lexer.rs) | Windows x64 검증 통과 |
| `r` | 86 | `LexR.cxx` | [`r_lexer.rs`](src/r_lexer.rs) | Windows x64 검증 통과 |
| `rebol` | 71 | `LexRebol.cxx` | [`rebol_lexer.rs`](src/rebol_lexer.rs) | Windows x64 검증 통과 |
| `registry` | 115 | `LexRegistry.cxx` | [`registry_lexer.rs`](src/registry_lexer.rs) | Windows x64 검증 통과 |
| `rust` | 111 | `LexRust.cxx` | [`rust_lexer.rs`](src/rust_lexer.rs) | Windows x64 검증 통과 |
| `sas` | 125 | `LexSAS.cxx` | [`sas_lexer.rs`](src/sas_lexer.rs) | Windows x64 검증 통과 |
| `scriptol` | 33 | `LexScriptol.cxx` | [`scriptol_lexer.rs`](src/scriptol_lexer.rs) | Windows x64 검증 통과 |
| `sinex` | 141 | `LexSINEX.cxx` | [`sinex_lexer.rs`](src/sinex_lexer.rs) | Windows x64 검증 통과 |
| `smalltalk` | 72 | `LexSmalltalk.cxx` | [`smalltalk_lexer.rs`](src/smalltalk_lexer.rs) | Windows x64 검증 통과 |
| `SML` | 97 | `LexSML.cxx` | [`sml_lexer.rs`](src/sml_lexer.rs) | Windows x64 검증 통과 |
| `sorcins` | 94 | `LexSorcus.cxx` | [`sorcus_lexer.rs`](src/sorcus_lexer.rs) | Windows x64 검증 통과 |
| `specman` | 59 | `LexSpecman.cxx` | [`specman_lexer.rs`](src/specman_lexer.rs) | Windows x64 검증 통과 |
| `spice` | 78 | `LexSpice.cxx` | [`spice_lexer.rs`](src/spice_lexer.rs) | Windows x64 검증 통과 |
| `stata` | 124 | `LexStata.cxx` | [`stata_lexer.rs`](src/stata_lexer.rs) | Windows x64 검증 통과 |
| `fcST` | 109 | `LexSTTXT.cxx` | [`sttxt_lexer.rs`](src/sttxt_lexer.rs) | Windows x64 검증 통과 |
| `TACL` | 93 | `LexTACL.cxx` | [`tal_lexer.rs`](src/tal_lexer.rs) | Windows x64 검증 통과 |
| `TAL` | 91 | `LexTAL.cxx` | [`tal_lexer.rs`](src/tal_lexer.rs) | Windows x64 검증 통과 |
| `tcl` | 25 | `LexTCL.cxx` | [`tcl_lexer.rs`](src/tcl_lexer.rs) | Windows x64 검증 통과 |
| `toml` | 136 | `LexTOML.cxx` | [`toml_lexer.rs`](src/toml_lexer.rs) | Windows x64 검증 통과 |
| `vb` | 8 | `LexVB.cxx` | [`vb_lexer.rs`](src/vb_lexer.rs) | Windows x64 검증 통과 |
| `vbscript` | 28 | `LexVB.cxx` | [`vb_lexer.rs`](src/vb_lexer.rs) | Windows x64 검증 통과 |
| `x12` | 128 | `LexX12.cxx` | [`x12_lexer.rs`](src/x12_lexer.rs) | Windows x64 검증 통과 |
| `xml` | 5 | `LexHTML.cxx` | [`html_lexer.rs`](src/html_lexer.rs) | Windows x64 검증 통과 |
| `yaml` | 48 | `LexYAML.cxx` | [`yaml_lexer.rs`](src/yaml_lexer.rs) | Windows x64 검증 통과 |
| `searchResult` | 150 | `LexSearchResult.cxx` | [`search_result_lexer.rs`](src/search_result_lexer.rs) | Windows x64 검증 통과 |

## 이번 전환 66개 ID

| 등록명 | 숫자 ID | 원본 소스 | Rust 구현 | 검증 상태 |
| --- | ---: | --- | --- | --- |
| `abaqus` | 84 | `LexAbaqus.cxx` | [`abaqus_lexer.rs`](src/abaqus_lexer.rs) | Windows x64 검증 통과 |
| `as` | 113 | `LexAsm.cxx` | [`asm_lexer.rs`](src/asm_lexer.rs) | Windows x64 검증 통과 |
| `asciidoc` | 134 | `LexAsciidoc.cxx` | [`asciidoc_lexer.rs`](src/asciidoc_lexer.rs) | Windows x64 검증 통과 |
| `asm` | 34 | `LexAsm.cxx` | [`asm_lexer.rs`](src/asm_lexer.rs) | Windows x64 검증 통과 |
| `au3` | 60 | `LexAU3.cxx` | [`au3_lexer.rs`](src/au3_lexer.rs) | Windows x64 검증 통과 |
| `baan` | 31 | `LexBaan.cxx` | [`baan_lexer.rs`](src/baan_lexer.rs) | Windows x64 검증 통과 |
| `bash` | 62 | `LexBash.cxx` | [`bash_lexer.rs`](src/bash_lexer.rs) | Windows x64 검증 통과 |
| `blitzbasic` | 66 | `LexBasic.cxx` | [`basic_lexer.rs`](src/basic_lexer.rs) | Windows x64 검증 통과 |
| `clarion` | 45 | `LexCLW.cxx` | [`clw_lexer.rs`](src/clw_lexer.rs) | Windows x64 검증 통과 |
| `clarionnocase` | 46 | `LexCLW.cxx` | [`clw_lexer.rs`](src/clw_lexer.rs) | Windows x64 검증 통과 |
| `COBOL` | 92 | `LexCOBOL.cxx` | [`cobol_lexer.rs`](src/cobol_lexer.rs) | Windows x64 검증 통과 |
| `coffeescript` | 102 | `LexCoffeeScript.cxx` | [`coffeescript_lexer.rs`](src/coffeescript_lexer.rs) | Windows x64 검증 통과 |
| `css` | 38 | `LexCSS.cxx` | [`css_lexer.rs`](src/css_lexer.rs) | Windows x64 검증 통과 |
| `d` | 79 | `LexD.cxx` | [`d_lexer.rs`](src/d_lexer.rs) | Windows x64 검증 통과 |
| `dart` | 138 | `LexDart.cxx` | [`dart_lexer.rs`](src/dart_lexer.rs) | Windows x64 검증 통과 |
| `dataflex` | 129 | `LexDataflex.cxx` | [`dataflex_lexer.rs`](src/dataflex_lexer.rs) | Windows x64 검증 통과 |
| `ecl` | 105 | `LexECL.cxx` | [`ecl_lexer.rs`](src/ecl_lexer.rs) | Windows x64 검증 통과 |
| `erlang` | 53 | `LexErlang.cxx` | [`erlang_lexer.rs`](src/erlang_lexer.rs) | Windows x64 검증 통과 |
| `errorlist` | 10 | `LexErrorList.cxx` | [`errorlist_lexer.rs`](src/errorlist_lexer.rs) | Windows x64 검증 통과 |
| `escseq` | 142 | `LexEscSeq.cxx` | [`escseq_lexer.rs`](src/escseq_lexer.rs) | Windows x64 검증 통과 |
| `f77` | 37 | `LexFortran.cxx` | [`fortran_lexer.rs`](src/fortran_lexer.rs) | Windows x64 검증 통과 |
| `fortran` | 36 | `LexFortran.cxx` | [`fortran_lexer.rs`](src/fortran_lexer.rs) | Windows x64 검증 통과 |
| `freebasic` | 75 | `LexBasic.cxx` | [`basic_lexer.rs`](src/basic_lexer.rs) | Windows x64 검증 통과 |
| `fsharp` | 132 | `LexFSharp.cxx` | [`fsharp_lexer.rs`](src/fsharp_lexer.rs) | Windows x64 검증 통과 |
| `gdscript` | 135 | `LexGDScript.cxx` | [`gdscript_lexer.rs`](src/gdscript_lexer.rs) | Windows x64 검증 통과 |
| `haskell` | 68 | `LexHaskell.cxx` | [`haskell_lexer.rs`](src/haskell_lexer.rs) | Windows x64 검증 통과 |
| `hollywood` | 130 | `LexHollywood.cxx` | [`hollywood_lexer.rs`](src/hollywood_lexer.rs) | Windows x64 검증 통과 |
| `ihex` | 118 | `LexHex.cxx` | [`hex_lexer.rs`](src/hex_lexer.rs) | Windows x64 검증 통과 |
| `julia` | 133 | `LexJulia.cxx` | [`julia_lexer.rs`](src/julia_lexer.rs) | Windows x64 검증 통과 |
| `kvirc` | 110 | `LexKVIrc.cxx` | [`kvirc_lexer.rs`](src/kvirc_lexer.rs) | Windows x64 검증 통과 |
| `latex` | 14 | `LexLaTeX.cxx` | [`latex_lexer.rs`](src/latex_lexer.rs) | Windows x64 검증 통과 |
| `literatehaskell` | 108 | `LexHaskell.cxx` | [`haskell_lexer.rs`](src/haskell_lexer.rs) | Windows x64 검증 통과 |
| `lua` | 15 | `LexLua.cxx` | [`lua_lexer.rs`](src/lua_lexer.rs) | Windows x64 검증 통과 |
| `magiksf` | 87 | `LexMagik.cxx` | [`magik_lexer.rs`](src/magik_lexer.rs) | Windows x64 검증 통과 |
| `markdown` | 98 | `LexMarkdown.cxx` | [`markdown_lexer.rs`](src/markdown_lexer.rs) | Windows x64 검증 통과 |
| `matlab` | 32 | `LexMatlab.cxx` | [`matlab_lexer.rs`](src/matlab_lexer.rs) | Windows x64 검증 통과 |
| `modula` | 101 | `LexModula.cxx` | [`modula_lexer.rs`](src/modula_lexer.rs) | Windows x64 검증 통과 |
| `mysql` | 89 | `LexMySQL.cxx` | [`mysql_lexer.rs`](src/mysql_lexer.rs) | Windows x64 검증 통과 |
| `nim` | 126 | `LexNim.cxx` | [`nim_lexer.rs`](src/nim_lexer.rs) | Windows x64 검증 통과 |
| `nimrod` | 96 | `LexNimrod.cxx` | [`nimrod_lexer.rs`](src/nimrod_lexer.rs) | Windows x64 검증 통과 |
| `nix` | 140 | `LexNix.cxx` | [`nix_lexer.rs`](src/nix_lexer.rs) | Windows x64 검증 통과 |
| `nsis` | 43 | `LexNsis.cxx` | [`nsis_lexer.rs`](src/nsis_lexer.rs) | Windows x64 검증 통과 |
| `octave` | 54 | `LexMatlab.cxx` | [`matlab_lexer.rs`](src/matlab_lexer.rs) | Windows x64 검증 통과 |
| `oscript` | 106 | `LexOScript.cxx` | [`oscript_lexer.rs`](src/oscript_lexer.rs) | Windows x64 검증 통과 |
| `pascal` | 18 | `LexPascal.cxx` | [`pascal_lexer.rs`](src/pascal_lexer.rs) | Windows x64 검증 통과 |
| `powerbasic` | 51 | `LexPB.cxx` | [`pb_lexer.rs`](src/pb_lexer.rs) | Windows x64 검증 통과 |
| `perl` | 6 | `LexPerl.cxx` | [`perl_lexer.rs`](src/perl_lexer.rs) | Windows x64 검증 통과 |
| `powerpro` | 95 | `LexPowerPro.cxx` | [`powerpro_lexer.rs`](src/powerpro_lexer.rs) | Windows x64 검증 통과 |
| `abl` | 83 | `LexProgress.cxx` | [`progress_lexer.rs`](src/progress_lexer.rs) | Windows x64 검증 통과 |
| `purebasic` | 67 | `LexBasic.cxx` | [`basic_lexer.rs`](src/basic_lexer.rs) | Windows x64 검증 통과 |
| `raku` | 131 | `LexRaku.cxx` | [`raku_lexer.rs`](src/raku_lexer.rs) | Windows x64 검증 통과 |
| `ruby` | 22 | `LexRuby.cxx` | [`ruby_lexer.rs`](src/ruby_lexer.rs) | Windows x64 검증 통과 |
| `sql` | 7 | `LexSQL.cxx` | [`sql_lexer.rs`](src/sql_lexer.rs) | Windows x64 검증 통과 |
| `srec` | 117 | `LexHex.cxx` | [`hex_lexer.rs`](src/hex_lexer.rs) | Windows x64 검증 통과 |
| `tads3` | 70 | `LexTADS3.cxx` | [`tads3_lexer.rs`](src/tads3_lexer.rs) | Windows x64 검증 통과 |
| `tcmd` | 103 | `LexTCMD.cxx` | [`tcmd_lexer.rs`](src/tcmd_lexer.rs) | Windows x64 검증 통과 |
| `tehex` | 119 | `LexHex.cxx` | [`hex_lexer.rs`](src/hex_lexer.rs) | Windows x64 검증 통과 |
| `tex` | 49 | `LexTeX.cxx` | [`tex_lexer.rs`](src/tex_lexer.rs) | Windows x64 검증 통과 |
| `troff` | 137 | `LexTroff.cxx` | [`troff_lexer.rs`](src/troff_lexer.rs) | Windows x64 검증 통과 |
| `txt2tags` | 99 | `LexTxt2tags.cxx` | [`txt2tags_lexer.rs`](src/txt2tags_lexer.rs) | Windows x64 검증 통과 |
| `verilog` | 56 | `LexVerilog.cxx` | [`verilog_lexer.rs`](src/verilog_lexer.rs) | Windows x64 검증 통과 |
| `vhdl` | 64 | `LexVHDL.cxx` | [`vhdl_lexer.rs`](src/vhdl_lexer.rs) | Windows x64 검증 통과 |
| `visualprolog` | 107 | `LexVisualProlog.cxx` | [`visualprolog_lexer.rs`](src/visualprolog_lexer.rs) | Windows x64 검증 통과 |
| `zig` | 139 | `LexZig.cxx` | [`zig_lexer.rs`](src/zig_lexer.rs) | Windows x64 검증 통과 |
| `objc` | 151 | `LexObjC.cxx` | [`objc_lexer.rs`](src/objc_lexer.rs) | Windows x64 검증 통과 |
| `user` | 152 | `LexUser.cxx` | [`user_lexer.rs`](src/user_lexer.rs) | Windows x64 검증 통과 |

## 검증 시 유의사항

- CharacterSetArray 생성·기본 문자 집합 조합·추가·포함 판별도 Rust로 이관했다.
  원본 인라인 비트 배열을 그대로 사용하며 힙 할당이나 전역 등록을 추가하지 않는다.
  15개 크기의 클래스 배치·복사, signed char·경계·NUL·자기 참조 입력을 GNU/MSVC
  x64에서 원본과 비교한다. 같은 헤더의 나머지 constexpr 분류 함수는 네이티브다.

- OptionSet의 옵션 등록·조회, 원문 값·설명 보관, 값 변경 판단과 키워드 목록
  설명 조합도 Rust로 이관했다. C++ 어댑터는 원본 클래스 배치·가상 함수와
  불투명 멤버 포인터를 유지하고 실제 네이티브 필드에 값을 쓴다. 문자열 할당
  예외는 Rust 프레임을 통과하지 않는다. 원본 헤더와 GNU/MSVC x64로 비교한다.

- 공통 문서 접근·들여쓰기·스타일 버퍼·StyleContext 커서 알고리즘도 Rust로 이관했다.
  제품 빌드에서는 원본 Accessor.cxx·LexAccessor.cxx·StyleContext.cxx를 제외하며,
  인라인 알고리즘은 빌드 출력에 생성한 ABI 선언 헤더로 교체한다. C++에는 문서
  인터페이스 호출·클래스 저장소와 아직 이관되지 않은 다른 헤더 템플릿이 남아 있다.
  원본 헤더·소스를 별도 이름공간으로 빌드한 전용 비교는 GNU/MSVC x64에서 통과했다.

- 원본과의 비교는 제공 예제, 추가 경계 사례, LF/CRLF/CR, 속성 조합, 전체·부분·편집 후 재분석을 포함한다. 최종 실행 요약은 `target/verification/remaining-lexers-complete-x64/summary.json`에 기록한다.
- Magik과 ASM/as의 원본에는 특정 부분 요청 경계에서 진행하지 못하는 반복문이 있다. Rust는 요청 끝에서 종료하며, 해당 위험한 바이트 단위 경우는 Rust 종료 확인으로 분리한다. 전체·줄 단위·편집 후 비교는 유지한다.
- 외부 플러그인이 제공하는 렉서는 이 142개 내장 등록 ID 목록과 별개다. 외부 DLL의 언어 알고리즘을 Rust로 바꾸었다는 의미는 아니다.

검증 로그: `target/verification/lexer-native-final.log`, `target/verification/lexer-all66-final.log`.

최종 실행 파일: `target/release/notex.exe`. 실앱 비교: `target/verification/remaining-lexers-complete-x64/live-all66.json`.
