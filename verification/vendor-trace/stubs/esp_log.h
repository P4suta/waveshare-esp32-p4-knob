#pragma once

/* The trace holds pin, wait, and bus lines alone, so log lines go nowhere. */
#define ESP_LOG_DEBUG 4

#define ESP_LOGE(tag, format, ...) ((void)(tag))
#define ESP_LOGW(tag, format, ...) ((void)(tag))
#define ESP_LOGI(tag, format, ...) ((void)(tag))
#define ESP_LOGD(tag, format, ...) ((void)(tag))
#define ESP_LOGV(tag, format, ...) ((void)(tag))
#define ESP_EARLY_LOGE(tag, format, ...) ((void)(tag))

static inline void esp_log_level_set(const char *tag, int level)
{
    (void)tag;
    (void)level;
}
