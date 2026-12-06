# rtl9617c-factory

RTL9617C 平台 Factory 镜像生成工具。从原厂备份的 U-Boot `env` 或 `ubi_device` 分区中提取硬件身份与校准数据，按固定偏移生成 Factory bin，写入 UBI static 卷 `factory`。

| model | 设备 | 镜像大小 | 必需输入 | 数据来源（RAW分区 - 子容器 - 子文件） |
| --- | --- | --- | --- | --- |
| `tianyi-tyfza1-2p5g` | 天邑 TYFZA1（Wi-Fi + 光校准 + FPGA） | 8 MiB | `--device` | 1. `mtd4(ubi_device)` -> `ubi_Config` -> `config_hs.xml` / `config.xml`/`rtkbosa_k.bin`/`rtkoltbosa_k.bin`；2. `mtd4(ubi_device)` -> `ubi_fpga` |
| `tianyi-tyfca1-2p5g` | 天邑 TYFCA1（FTTR 从机，无 FPGA；Wi-Fi 校准已预置） | 64 KiB | `--device` | `mtd4(ubi_device)` -> `ubi_Config` -> `config_hs.xml` / `config.xml` / `config_hs_bak.xml` / `rtkbosa_k.bin` |
| `youhua-pt1500-h10-ct-2p5g` | 友华 PT1500-H10（无 Wi-Fi / 无 FPGA） | 64 KiB | `--env`（可选 `--env2`） | `mtd1(env)/mtd2(env2)` -> `env` -> `kp_*` |
| `youhua-pt1570-h10-cu-2p5g` | 友华 PT1570-H10-CU 2.5G（双频 Wi-Fi） | 64 KiB | `--device` | 1. `mtd4(ubi_device)` -> `ubi_Config` -> `config_hs.xml`/`config.xml`/`config_hs_bak.xml`；2. `mtd4(ubi_device)` -> `ubi_apps` -> `config_hs_bak.xml` |

## 构建与用法

```sh
cargo build --release --locked
```

```sh
rtl9617c-factory build --model <model> [--env <env.bin> [--env2 <env2.bin>]] [--device <ubi_device.bin>] -o <factory.bin>
rtl9617c-factory dump  --model <model> [--env <env.bin> [--env2 <env2.bin>]] [--device <ubi_device.bin>]
```

示例：

```sh
rtl9617c-factory build --model tianyi-tyfza1-2p5g --device mtd4-ubi_device.bin -o tyfza1-factory.bin
rtl9617c-factory build --model tianyi-tyfca1-2p5g --device mtd4-ubi_device.bin -o tyfca1-factory.bin
rtl9617c-factory build --model youhua-pt1500-h10-ct-2p5g --env mtd1_env.bin --env2 mtd2_env2.bin -o pt1500-factory.bin
rtl9617c-factory build --model youhua-pt1570-h10-cu-2p5g --device mtd4-ubi_device.bin -o pt1570-factory.bin
```

`build` 输出镜像并打印各段偏移、大小与 CRC32；`dump` 打印提取到的字段摘要。

## Factory 镜像格式

- 各字段按固定偏移存放，不随机型变化；未采集或未使用的字节保持 `0xFF`。
- 多字节整数为小端（LE）；ASCII 字符串以 `0x00` 结尾，后续字节保持 `0xFF`。

| 偏移 | 容量 | 字段 | 类型 | `tianyi-tyfza1-2p5g` | `tianyi-tyfca1-2p5g` | `youhua-pt1570-h10-cu-2p5g` | `youhua-pt1500-h10-ct-2p5g` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `0x001000` | `0x10` | `BASE_MAC` | 6B MAC + 4B count | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml`（`ELAN_MAC_ADDR`，count=3） | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml`（`ELAN_MAC_ADDR`，count=3） | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml`（`ELAN_MAC_ADDR`，count=3） | `mtd1(env)/mtd2(env2)` - `env` - `kp_ucaBaseMacAddr` + `kp_ulNumMacAddrs` |
| `0x001010` | `0x06` | `EPON_MAC` | 6B MAC | `mtd4(ubi_device)` - `ubi_Config` - `config.xml`（`EPON_LLID_TBL.macAddr`，无则回退 `BASE_MAC`） | `mtd4(ubi_device)` - `ubi_Config` - `config.xml`（`EPON_LLID_TBL` 为空链，回退 `BASE_MAC`） | `mtd4(ubi_device)` - `ubi_Config` - `config.xml`（`EPON_LLID_TBL.macAddr`，无则回退 `BASE_MAC`） | `mtd1(env)/mtd2(env2)` - `env` - `kp_ucaBaseMacAddr`（等于 `BASE_MAC`） |
| `0x001020` | `0x10` | `PON_SN` | ASCII | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml`（`GPON_SN`） | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml`（`GPON_SN`） | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml`（`GPON_SN`） | `mtd1(env)/mtd2(env2)` - `env` - `kp_szXponSN` |
| `0x001030` | `0x20` | `DEVICE_SN` | ASCII | `0xFF` | `0xFF` | `0xFF` | `mtd1(env)/mtd2(env2)` - `env` - `kp_szSerialNumber` |
| `0x001050` | `0x10` | `PON_VENDOR_ID` | ASCII | `config_hs.xml`（`PON_VENDOR_ID`，无则取 `GPON_SN` 前 4 字节） | 同左 | 同左 | `env` - `kp_szXponSN` 前 4 字节（无则取 `kp_szVendor`） |
| `0x001060` | `0x10` | `OAM_MODEL` | ASCII | `config_hs.xml`（`EPON_ONU_MODEL`） | 同左 | 同左 | `env` - `kp_szOamModel`（无则由 `kp_szProductClass` 派生 4 字符） |
| `0x001070` | `0x20` | `EQUIPMENT_ID` | ASCII | `config_hs.xml`（`GPON_ONU_MODEL` / `EPON_EXTONU_MODEL` / `HW_CWMP_PRODUCTCLASS`） | 同左 | 同左 | `env` - `kp_szProductClass` |
| `0x001090` | `0x20` | `HARDWARE_VERSION` | ASCII | `config_hs.xml`（`HW_HWVER`） | 同左 | 同左 | `env` - `kp_szHwVersion` |
| `0x0010B0` | `0x20` | `SOFTWARE_VERSION` | ASCII | `config.xml`（`OMCI_SW_VER1` / `OMCI_SW_VER2` / `PROVINCE_SW_VERSION`） | 同左 | 同左 | `env` - 当前激活 `sw_version0/1` |
| `0x0010D0` | `0x10` | `OMCC_VERSION` | ASCII（`0xXX`） | `config.xml`（`OMCC_VER` 转十六进制，如 `0x80`） | 同左 | 同左 | `env` - `omcc_version`（无则 `0xFF`） |
| `0x002000` | `0x1000` | `WIFI_CAL_RADIO0`（5G `wlan0` 校准组装） | `TYFC0003`（284B） | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml` | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml`（`WIFI_SUPPORT=0`，两颗射频校准均已预置） | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml`（5G `wlan0` 校准组装） | `0xFF` |
| `0x003000` | `0x1000` | `WIFI_CAL_RADIO1`（2.4G `wlan1` 校准组装） | `TYFC0003`（284B） | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml` | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml`（`WIFI_SUPPORT=0`，两颗射频校准均已预置） | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml` | `0xFF` |
| `0x004000` | `0x0800` | `BOSA_CALIBRATION` | 二进制 | `mtd4(ubi_device)` - `ubi_Config` - `rtkbosa_k.bin`（1024B） | `mtd4(ubi_device)` - `ubi_Config` - `rtkbosa_k.bin`（1024B） | `0xFF` | `0xFF` |
| `0x004800` | `0x0400` | `BOSA_OLT_CALIBRATION` | 二进制 | `mtd4(ubi_device)` - `ubi_Config` - `rtkoltbosa_k.bin`（588B） | `0xFF`（卷内无 `rtkoltbosa_k.bin`） | `0xFF` | `0xFF` |
| `0x004C00` | `0x0080` | `FPGA_CIPHERTEXT` (FPGA密钥) | ASCII | `mtd4(ubi_device)` - `ubi_Config` - `config_hs.xml`（`HW_OLTFPGA_CIPHERTEXT`，无则 `0xFF`） | `0xFF`（`HW_OLTFPGA_CIPHERTEXT` 全零，视为未配置） | `0xFF` | `0xFF` |
| `0x010000` | `0x7E0000` | `FPGA_IMAGE` | 二进制 | `mtd4(ubi_device)` - `ubi_fpga` - 卷原始内容（4317184B） | 超出 64 KiB 镜像范围（无 `ubi_fpga` 卷） | 超出 64 KiB 镜像范围 | 超出 64 KiB 镜像范围 |

## 刷入与注意事项

- **刷入方式**：将生成的 Factory bin 整体写入 UBI static 卷 `factory`（`ubiupdatevol` 或 U-Boot `ubi write`）。PT1570 可在 `rtl9617c-uboot`（`youhua-pt1570-h10-cu-2p5g`）的 Web 恢复页 **Factory** 上传完整 65,536 字节镜像（[卷定义](https://github.com/lyq1996/rtl9617c-uboot/blob/main/board/youhua/pt1570-h10-cu/layout.c) · [defconfig](https://github.com/lyq1996/rtl9617c-uboot/blob/main/configs/youhua-pt1570-h10-cu-2p5g_defconfig)）。
- **收录范围**：保留产线硬件身份、PON 终端标识（Vendor ID / OAM Model / Equipment ID / 软硬件版本 / OMCC 版本）与校准数据，不收录 LOID/PLOAM 密码、默认 SSID/密码等用户业务配置。

## 扩展新机型

1. 在 `src/profile.rs` 的 `MODELS` 中追加机型定义并实现提取函数（可复用 `src/source/` 中的提取模块）。
2. 如需新字段，在 `src/layout.rs` 的 `FIELDS` 中追加偏移、容量与字段类型即可，`build` 与 `dump` 会自动识别。
