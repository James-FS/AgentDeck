# AgentDeck Windows 桌面版打包与更新指南

## 当前交付状态

Windows x64 桌面客户端已实现。安装后可从开始菜单进入资源库，继续使用本机客户端和项目扫描、Skill 管理及配置操作。重复启动会切回已有窗口。会话过期或后台退出后，可在窗口内点击「重新连接」。

`0.1.0` 已通过本机首次安装、同版本覆盖安装、卸载重装和隔离数据保留验证。现有安装包未签名。全新离线 Windows 与不同版本间的覆盖升级仍需单独验收。上一轮浏览器回归还发现资源表在 `1366 × 768` 下横向溢出。

## 源码更新后重新生成 EXE

在 **Windows x64** 上打开 PowerShell，进入 AgentDeck 仓库根目录。使用项目固定的 Node.js `24.7.0` 和 pnpm `11.22.0`。桌面构建最低需要 Node.js `22.13.0` 和 npm `10.9.0`。首次下载 Electron 和打包依赖需要联网。

第一次使用这个工作区，或项目更新带来了依赖和锁文件变化时，同步仓库依赖。

```powershell
pnpm install --frozen-lockfile
```

每次修改界面、后端或桌面代码后，在仓库根目录运行以下命令即可。命令会重建 Vue 和桌面服务、生成程序目录和安装器，并实际启动打包后的桌面程序做隔离验收。

```powershell
pnpm desktop:make
```

成功后，终端末尾的 `Windows installer:` 行会打印本次安装包的完整路径。每次构建创建新的 `run-*` 目录，以本次成功输出的路径为准。

| 要做什么 | 使用哪个文件 |
| --- | --- |
| 在本机安装或发给别人安装 | `work/desktop-packaging/run-*/stage/out/make/squirrel.windows/x64/AgentDeck-Setup-x64.exe`，复制这个文件即可 |
| 直接运行打包结果 | `work/desktop-packaging/run-*/stage/out/AgentDeck-win32-x64/AgentDeck.exe`，复制时保留整个 `AgentDeck-win32-x64` 目录 |

如果只想验证可直接运行的程序目录，可以执行 `pnpm desktop:verify`。这条命令的产物路径会出现在 `Packaged executable:` 行。

## 生成新版本并覆盖安装

日常自测可沿用当前版本号。需要交付新版时，先提高桌面包版本。以下示例从 `0.1.0` 升到 `0.1.1`，会同时更新桌面打包用的 `package.json` 和 `package-lock.json`。

```powershell
npm --prefix .\apps\desktop\packaging version 0.1.1 --no-git-tag-version --ignore-scripts
pnpm desktop:make
```

退出正在运行的 AgentDeck，双击新生成的 `AgentDeck-Setup-x64.exe` 覆盖安装，再从开始菜单打开 AgentDeck。安装包文件名固定，可以用 Windows 文件属性的「详细信息 → 产品版本」确认拿到的是哪一版。

程序安装在 `%LOCALAPPDATA%\AgentDeckDesktop`。收藏、来源登记、操作记录和备份默认存放在 `%LOCALAPPDATA%\AgentDeck`。设置过 `AGENTDECK_HOME` 时，数据以该变量指向的目录为准。覆盖安装和卸载重装继续使用原数据目录。

## 安装验收

在尚未安装 AgentDeck 的 Windows x64 测试用户下运行仓库自带的脚本。它会实际安装、覆盖安装、卸载和重装，检查开始菜单快捷方式、程序启动和测试数据库的保留情况，结束后卸载测试应用。

```powershell
$setup = Read-Host '粘贴本次 Windows installer 输出的完整路径'
powershell -NoProfile -File .\apps\desktop\verify-installer.ps1 -SetupPath $setup
```

交付新版本前，可以另用安装着上一版的测试用户验证跨版本覆盖，确认启动后仍能读到原有收藏、项目和操作记录。

## 打包失败时

- **仓库依赖校验失败**。如果刚同步了项目，确认 `pnpm-lock.yaml` 与依赖清单来自同一份代码。自己改过仓库依赖时，运行 `pnpm install` 更新锁文件，再重新打包。
- **桌面打包阶段的 `npm ci` 失败**。如果修改过 `apps/desktop/packaging/package.json` 的依赖，运行 `npm --prefix .\apps\desktop\packaging install --package-lock-only --ignore-scripts` 同步桌面锁文件，然后重试 `pnpm desktop:make`。
- **构建未通过验收**。查看终端报错，并核对这次构建的 `run-*` 下的 `smoke 验证/result.json`（如果已生成）。以构建命令成功退出并打印安装器路径为交付条件。
