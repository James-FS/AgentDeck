# Windows 开发环境排障

[问题索引](README.md) · [构建与发布](../../development/构建与发布.md)。下列证据路径均相对于新版工作树。

## Cargo 测试同时报 PermissionDenied

**历史已定位。** `docs/refactor/toolchain.md` 第 6 节和 `ci.md` 记录了受控环境中创建 .tmp 目录失败，而编译可以成功的情况。先看报错发生在临时目录创建、资源写入还是 Junction 创建。只有第一种适用本条。

在独占环境中核对 TEMP 和 TMP 的实际值及可写性。两者指向任务自己的临时目录，CARGO_TARGET_DIR 也与其他任务隔离。早期资料把临时目录设在 src-tauri/target 下，当前打包会拒绝该目录，按 P7 指南改用独立 work 子目录。仅复测首个失败用例。不要修改系统权限或清理共享目录。

## 找不到工具、头文件或离线依赖

**按阶段定位。** Rust 版本异常先核对命令是否在 src-tauri 环境读取 rust-toolchain.toml。找不到 cl.exe、rc.exe 或 Windows 头文件时，对照 packaging.ps1 中 MSVC、SDK 版本与 PATH、INCLUDE、LIB。离线依赖缺失则核对锁文件和对应缓存，不能删除锁文件或跳过校验。普通开发环境和打包脚本设置的链接参数应分开记录。

## 修改了源码，测试仍然运行旧逻辑

**历史已定位。** P7-14 首轮将源码复制到隔离环境时保留旧时间戳，Cargo 没有重新编译。修复后第一份 green.log 仍是失败结果。详见 `docs/refactor/p7-release-gap-audit.md` 的 green2.log 与 build-fixed.log 记录。

先核对工作树源码和编译副本的哈希、编译日志、实际启动文件路径与摘要。必要时换用本任务的独立输出重新生成候选。不要改动其他人的源码时间戳。验收时用同一最小输入对照修复前后结果。

## 打包提示 target must be absent 或 changed during packaging

**脚本检查。** 前者来自 Assert-NoSourceTarget，后者来自 Assert-SameManifest。前者检查源码目录下的 target，另设 CARGO_TARGET_DIR 并不会移除已存在的目录。后者应根据 Frontend、Backend 或 Packaging 标签对照相应清单，检查是否有并发生成绑定或源文件变动。

改用独占、可复原的候选输入。不要清空共享 target、删改清单或关闭比较。复核本轮 artifacts.csv 与载荷摘要。
