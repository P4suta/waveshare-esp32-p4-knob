#include <stdbool.h>

#include "esp_err.h"
#include "esp_log.h"

/*
 * A start of the coprocessor that passed its boot leaves a receive task and the state of the link behind on success and on failure.
 * The component of the coprocessor gives neither back, and a second start would run a second receive task on the same link.
 * The link options of this component route the boot and the firmware load of each start through the functions below.
 * A start that reached the firmware load makes each later start fail at once, until the program starts again.
 * A start that failed at its boot hands its resources back, so a later start may run.
 */

static const char *TAG = "knob_coprocessor";

esp_err_t __real_esp_extconn_boot(void);
/* The firmware load takes the configuration of the start, and the pointer passes through unchanged. */
esp_err_t __real_esp_extconn_fw_init(void *config);

/* A start reached the firmware load. */
static bool s_loaded;

esp_err_t __wrap_esp_extconn_boot(void)
{
    if (s_loaded) {
        ESP_LOGE(TAG, "The coprocessor took its firmware once, so only a restart of the program starts it again");
        return ESP_ERR_INVALID_STATE;
    }
    return __real_esp_extconn_boot();
}

esp_err_t __wrap_esp_extconn_fw_init(void *config)
{
    s_loaded = true;
    return __real_esp_extconn_fw_init(config);
}
