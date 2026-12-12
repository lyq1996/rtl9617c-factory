# rtl9617c-factory

RTL9617C 平台 Factory 镜像生成工具。从原厂备份的 U-Boot `env`、`static_conf` 或 `ubi_device` 分区中提取硬件身份与校准数据，按与 [rtl9617c-openwrt](https://github.com/lyq1996/rtl9617c-openwrt) 设备树 `ubi-volume-factory` 一致的固定偏移生成 Factory bin，写入 UBI static 卷 `factory`。

| model（别名） | 设备 | OpenWrt 设备树 | 镜像大小 | 必需输入 | 数据来源（RAW分区 - 子容器 - 子文件） |
| --- | --- | --- | --- | --- | --- |
| `tianyi-tyfza1-2p5g` | 天邑 TYFZA1 2.5G（FPGA + Wi-Fi + 光校准） | `rtl9617c-tianyi-tyfza1-2p5g.dts` | 8 MiB | `--device` | 1. `mtd4(ubi_device)` -> `ubi_Config` -> `config_hs.xml` / `config.xml` / `rtkbosa_k.bin` / `rtkoltbosa_k.bin`；2. `mtd4(ubi_device)` -> `ubi_fpga` |
| `tianyi-tyfza1-4ge` | 天邑 TYFZA1 4GE（FPGA + Wi-Fi + 光校准） | `rtl9617c-tianyi-tyfza1-4ge.dts` | 8 MiB | `--device` | 同 `tianyi-tyfza1-2p5g` |
| `tianyi-tyfza1-2p5g-asic` | 天邑 TYFZA1 2.5G ASIC（UMM1001M，无 SPI FPGA 比特流） | `rtl9617c-tianyi-tyfza1-2p5g-asic.dts` | 8 MiB | `--device` | `mtd4(ubi_device)` -> `ubi_Config` -> `config_hs.xml` / `config.xml` / `rtkbosa_k.bin` / `rtkoltbosa_k.bin` |
| `tianyi-tyfza1-4ge-asic` | 天邑 TYFZA1 4GE ASIC（UMM1001M，无 SPI FPGA 比特流） | `rtl9617c-tianyi-tyfza1-4ge-asic.dts` | 8 MiB | `--device` | 同 `tianyi-tyfza1-2p5g-asic` |
| `tianyi-tyfca1-2p5g` | 天邑 TYFCA1 2.5G（FTTR 从机，无 FPGA；Wi-Fi 校准已预置） | `rtl9617c-tianyi-tyfca1-2p5g.dts` | 64 KiB | `--device` | `mtd4(ubi_device)` -> `ubi_Config` -> `config_hs.xml` / `config.xml` / `rtkbosa_k.bin` |
| `youhua-pt1500-h10-ct-2p5g`<br>（`youhua-pt1500-h10-2p5g`） | 友华 PT1500-H10 2.5G（无 Wi-Fi / 无 FPGA） | `rtl9617c-pt1500-h10-2p5g.dts` | 64 KiB | `--env`（可选 `--env2`） | `mtd1(env)`/`mtd2(env2)` -> `env` -> `kp_*` / `sw_version0/1` |
| `youhua-pt1500-h01-2p5g`<br>（`youhua-pt1500-h01-ct-2p5g`） | 友华 PT1500-H01 2.5G（无 FXS / 无 Wi-Fi / 无 FPGA） | `rtl9617c-pt1500-h01-2p5g.dts` | 64 KiB | `--env`（可选 `--env2`） | 同 `youhua-pt1500-h10-ct-2p5g` |
| `youhua-pt1570-h10-cu-2p5g` | 友华 PT1570-H10-CU 2.5G（联通版，双频 Wi-Fi） | `rtl9617c-pt1570-h10-cu.dts` | 64 KiB | `--device` | `mtd4(ubi_device)` -> `ubi_Config` -> `config_hs.xml` / `config.xml` / 可选 `rtkbosa_k.bin`（同时检查 `ubi_Config`/`ubi_apps` 中的 `config_hs_bak.xml`，不一致时告警并采用 `config_hs.xml`） |
| `youhua-pt1570-h10-ct-2p5g` | 友华 PT1570-H10-CT 2.5G（电信版，双频 Wi-Fi；Factory 字段与 CU 相同） | 与 `rtl9617c-pt1570-h10-cu.dts` 字段布局一致 | 64 KiB | `--env`（可选 `--env2`）+ `--static-conf` | 1. `mtd1(env)`/`mtd2(env2)` -> `env` -> `kp_*` / `sw_version0/1`；2. `mtd3(static_conf)` -> `NV_CFG` -> `HW_*` |
| `youhua-pt1570-r10-4ge`<br>（`youhua-pt1570-r10-cu-4ge`） | 友华 PT1570-R10 4GE（联通版，4×GE + 双频 Wi-Fi） | `rtl9617c-pt1570-r10-4ge.dts` | 64 KiB | `--device` | 同 `youhua-pt1570-h10-cu-2p5g` |

> **说明**：
> - `youhua-pt1570-h10-cu-2p5g` 与 `youhua-pt1570-h10-ct-2p5g` 生成的 **Factory 镜像字段布局完全相同**（64 KiB，含 `0x1000..0x10E0` 身份字段、`0x2000`/`0x3000` 双频 `TYFC0003` Wi-Fi 校准与 `0x4000` BOSA 校准槽位），仅原厂备份的数据存放位置不同：联通版（CU）使用 Realtek `ubi_Config` XML，电信版（CT）身份在 `env`/`env2`（`kp_*`）、双频 Wi-Fi 校准在 `mtd3(static_conf)`（`/** NV_CFG **/`）。
> - `tianyi-tyfza1-2p5g-asic` 与 `tianyi-tyfza1-4ge-asic`（V1.0.5+ UMM1001M 硬连线 OLT ASIC）不写入 `FPGA_CIPHERTEXT` 和 `FPGA_IMAGE`（保持 `0xFF`），但镜像大小保持 8 MiB 以匹配 `rtl9617c-uboot` 统一的 `tianyi-tyfza1_defconfig`（`CONFIG_RTK_FACTORY_SIZE=0x800000`）与 OpenWrt 设备树 `nvmem-layout`。

## 构建与用法

```sh
cargo build --release --locked
```

```sh
rtl9617c-factory build --model <model> [--env <env.bin> [--env2 <env2.bin>]] [--static-conf <static_conf.bin>] [--device <ubi_device.bin>] -o <factory.bin>
rtl9617c-factory dump  --model <model> [--env <env.bin> [--env2 <env2.bin>]] [--static-conf <static_conf.bin>] [--device <ubi_device.bin>]
```

示例：

```sh
# 天邑 TYFZA1（FPGA：2.5G / 4GE；ASIC：2.5G / 4GE）
rtl9617c-factory build --model tianyi-tyfza1-2p5g      --device mtd4-ubi_device.bin -o tyfza1-factory.bin
rtl9617c-factory build --model tianyi-tyfza1-4ge       --device mtd4-ubi_device.bin -o tyfza1-4ge-factory.bin
rtl9617c-factory build --model tianyi-tyfza1-2p5g-asic --device mtd4-ubi_device.bin -o tyfza1-asic-factory.bin
rtl9617c-factory build --model tianyi-tyfza1-4ge-asic  --device mtd4-ubi_device.bin -o tyfza1-4ge-asic-factory.bin

# 天邑 TYFCA1
rtl9617c-factory build --model tianyi-tyfca1-2p5g      --device mtd4-ubi_device.bin -o tyfca1-factory.bin

# 友华 PT1500（H10 / H01）
rtl9617c-factory build --model youhua-pt1500-h10-ct-2p5g --env mtd1_env.bin --env2 mtd2_env2.bin -o pt1500-h10-factory.bin
rtl9617c-factory build --model youhua-pt1500-h01-2p5g    --env mtd1_env.bin --env2 mtd2_env2.bin -o pt1500-h01-factory.bin

# 友华 PT1570（H10-CU / H10-CT / R10）
rtl9617c-factory build --model youhua-pt1570-h10-cu-2p5g --device mtd4-ubi_device.bin -o pt1570-cu-factory.bin
rtl9617c-factory build --model youhua-pt1570-h10-ct-2p5g --env mtd1-env.bin --env2 mtd2-env2.bin --static-conf mtd3-static_conf.bin -o pt1570-ct-factory.bin
rtl9617c-factory build --model youhua-pt1570-r10-4ge     --device mtd4-ubi_device.bin -o pt1570-r10-factory.bin
```

`build` 输出镜像并打印各段偏移、大小与 CRC32；`dump` 打印提取到的字段摘要。

## Factory 镜像格式

- 各字段按固定偏移存放，不随机型变化，与 `rtl9617c-openwrt` 设备树 `ubi_factory` 的 `nvmem-layout` 逐项对应；未采集或未使用的字节保持 `0xFF`。
- 多字节整数为小端（LE）；ASCII 字符串以 `0x00` 结尾，后续字节保持 `0xFF`。

| 偏移 | 容量 | 字段 | 类型 | `tyfza1-2p5g` / `tyfza1-4ge`（FPGA） | `tyfza1-2p5g-asic` / `tyfza1-4ge-asic`（ASIC） | `tyfca1-2p5g` | `pt1570-h10-cu-2p5g` / `pt1570-r10-4ge` | `pt1570-h10-ct-2p5g` | `pt1500-h10-ct-2p5g` / `pt1500-h01-2p5g` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `0x001000` | `0x10` | `BASE_MAC` | 6B MAC + 4B count | `ubi_Config/config_hs.xml`（`ELAN_MAC_ADDR`，count=3） | 同左 | 同左 | 同左 | `env`/`env2`（`kp_ucaBaseMacAddr` + `kp_ulNumMacAddrs`） | 同左 |
| `0x001010` | `0x06` | `EPON_MAC` | 6B MAC | `ubi_Config/config.xml`（`EPON_LLID_TBL.macAddr`，无则回退 `BASE_MAC`） | 同左 | 同左（空链回退 `BASE_MAC`） | 同左 | `env`/`env2`（等于 `BASE_MAC`） | 同左 |
| `0x001020` | `0x10` | `PON_SN` | ASCII | `ubi_Config/config_hs.xml`（`GPON_SN`） | 同左 | 同左 | 同左 | `env`/`env2`（`kp_szXponSN`） | 同左 |
| `0x001030` | `0x20` | `DEVICE_SN` | ASCII | `0xFF` | `0xFF` | `0xFF` | `0xFF` | `env`/`env2`（`kp_szSerialNumber`） | 同左 |
| `0x001050` | `0x10` | `PON_VENDOR_ID` | ASCII | `config_hs.xml`（`PON_VENDOR_ID`，无则取 `GPON_SN` 前 4 字节） | 同左 | 同左（预留位向前兼容写入） | 同左 | `env`/`env2`（`kp_szPonVendorId` / `kp_szXponSN` 前 4 字节 / `kp_szVendor`） | 同左 |
| `0x001060` | `0x10` | `OAM_MODEL` | ASCII | `config_hs.xml`（`EPON_ONU_MODEL`） | 同左 | 同左 | 同左 | `env`/`env2`（`kp_szOamModel` / 由 `kp_szProductClass` 派生 4 字符，如 `1570`） | 同左（如 `1500`） |
| `0x001070` | `0x20` | `EQUIPMENT_ID` | ASCII | `config_hs.xml`（`GPON_ONU_MODEL` / `EPON_EXTONU_MODEL` / `HW_CWMP_PRODUCTCLASS`） | 同左 | 同左 | 同左 | `env`/`env2`（`kp_szProductClass`） | 同左 |
| `0x001090` | `0x20` | `HARDWARE_VERSION` | ASCII | `config_hs.xml`（`HW_HWVER`） | 同左 | 同左 | 同左 | `env`/`env2`（`kp_szHwVersion`） | 同左 |
| `0x0010B0` | `0x20` | `SOFTWARE_VERSION` | ASCII | `config.xml`（`OMCI_SW_VER1` / `OMCI_SW_VER2` / `PROVINCE_SW_VERSION`） | 同左 | 同左 | 同左 | `env`/`env2`（按 `sw_active` 取 `sw_version0/1`） | 同左 |
| `0x0010D0` | `0x10` | `OMCC_VERSION` | ASCII（`0xXX`） | `config.xml`（`OMCC_VER` 转十六进制，如 `0x80`/`0xb0`） | 同左 | 同左 | 同左 | `env`/`env2`（`omcc_version`，无则 `0xFF`） | 同左 |
| `0x002000` | `0x1000` | `WIFI_CAL_RADIO0`（5G 校准组装） | `TYFC0003`（284B） | `config_hs.xml`（`WLAN0`，MAC=`BASE+2`） | 同左 | 同左（`WIFI_SUPPORT=0` 仍含实测校准） | 同左 | `mtd3(static_conf)` `NV_CFG`（按 FEM 类型映射，CT 默认 `WLAN1`=5G，MAC=`BASE+2`，缺省 diff 补 0） | `0xFF` |
| `0x003000` | `0x1000` | `WIFI_CAL_RADIO1`（2.4G 校准组装） | `TYFC0003`（284B） | `config_hs.xml`（`WLAN1`，MAC=`BASE+1`） | 同左 | 同左 | 同左 | `mtd3(static_conf)` `NV_CFG`（CT 默认 `WLAN0`=2.4G，MAC=`BASE+1`，缺省 diff 补 0） | `0xFF` |
| `0x004000` | `0x0400` | `BOSA_CALIBRATION` | 二进制 | `ubi_Config/rtkbosa_k.bin`（1024B） | 同左 | 同左 | 可选 `ubi_Config/rtkbosa_k.bin`（自带 EEPROM 机型无此文件，保持 `0xFF`） | `0xFF`（BOSA 使用模组 EEPROM） | `0xFF` |
| `0x004800` | `0x0400` | `BOSA_OLT_CALIBRATION` | 二进制 | `ubi_Config/rtkoltbosa_k.bin`（588B） | 同左 | `0xFF` | `0xFF` | `0xFF` | `0xFF` |
| `0x004C00` | `0x0080` | `FPGA_CIPHERTEXT`（FPGA 密钥） | ASCII | `config_hs.xml`（`HW_OLTFPGA_CIPHERTEXT`，空或全零时保持 `0xFF`） | `0xFF`（ASIC 无需密钥） | `0xFF` | `0xFF` | `0xFF` | `0xFF` |
| `0x010000` | `0x7E0000` | `FPGA_IMAGE` | 二进制 | `mtd4(ubi_device)` -> `ubi_fpga`（4317184B） | `0xFF`（ASIC 无需比特流） | 超出 64 KiB 镜像范围 | 超出 64 KiB 镜像范围 | 超出 64 KiB 镜像范围 | 超出 64 KiB 镜像范围 |

## 刷入与注意事项

- **刷入方式**：将生成的 Factory bin 整体写入 UBI static 卷 `factory`（`ubiupdatevol`、U-Boot `ubi write`，或在 [rtl9617c-uboot](https://github.com/lyq1996/rtl9617c-uboot) Web 恢复页的 **Factory** 栏上传完整镜像：TYFZA1 系列为 8 MiB，TYFCA1 / PT1500 / PT1570 系列为 64 KiB）。
- **`config_hs_bak.xml` 差异提示**：联通 PT1570 / 天邑等机型在装维改写 `config_hs.xml`（如 OUI、设备型号）后，`ubi_Config` 或 `ubi_apps` 中的出厂备份 `config_hs_bak.xml` 可能仍停留在模板值。工具会向 `stderr` 打印告警并继续以当前生效的 `config_hs.xml` 为准。
- **收录范围**：保留产线硬件身份、PON 终端标识（Vendor ID / OAM Model / Equipment ID / 软硬件版本 / OMCC 版本）与校准数据，不收录 LOID/PLOAM 密码、默认 SSID/密码等用户业务配置。

## 扩展新机型

1. 在 `src/profile.rs` 的 `MODELS` 中追加机型定义（支持 `aliases` 兼容 OpenWrt DTS 与 U-Boot 目标名）并复用 `src/source/` 中的提取模块（`realtek` / `keyparam` / `nvcfg`）。
2. 如需新字段，在 `src/layout.rs` 的 `FIELDS` 中追加偏移、容量与字段类型即可，`build` 与 `dump` 会自动识别。
