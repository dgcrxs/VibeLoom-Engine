/* VibeLoom / 织界 · 窄 ABI 契约（C11，单一版本化头文件）
 * 本轮 v0.1.0 仅预留骨架，不实装 C 内核与原生插件加载。
 * 纪律：C 不持状态、不持时钟；状态主权归 vibeloom-world。
 */
#ifndef VIBELOOM_ABI_H
#define VIBELOOM_ABI_H

#include <stdint.h>

#define VIBELOOM_ABI_VERSION 1u
#define VIBELOOM_ABI_MAGIC   0x564C4142u /* "VLAB" */

typedef struct vibeloom_module_manifest {
    uint32_t magic;         /* VIBELOOM_ABI_MAGIC */
    uint32_t abi_version;   /* VIBELOOM_ABI_VERSION */
    uint32_t node_type_base;/* 节点类型起始 discriminant（末尾追加） */
    uint32_t node_type_count;
} vibeloom_module_manifest_t;

/* 加载时版本校验：返回 0 成功，非 0 版本错配 */
int vibeloom_abi_check_version(uint32_t abi_version);

#endif /* VIBELOOM_ABI_H */
