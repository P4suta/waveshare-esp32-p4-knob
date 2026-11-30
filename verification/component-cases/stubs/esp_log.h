#pragma once

/* The host cases judge the returned codes, so the log lines of the framework drop with their arguments unread. */
#define ESP_LOG_DROPPED(tag, ...) ((void)(tag))
#define ESP_LOGE(tag, ...) ESP_LOG_DROPPED(tag)
#define ESP_LOGW(tag, ...) ESP_LOG_DROPPED(tag)
#define ESP_LOGI(tag, ...) ESP_LOG_DROPPED(tag)
#define ESP_LOGD(tag, ...) ESP_LOG_DROPPED(tag)
#define ESP_LOGV(tag, ...) ESP_LOG_DROPPED(tag)
