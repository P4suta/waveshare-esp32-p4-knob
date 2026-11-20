#include <stddef.h>
#include <sys/lock.h>

#include "esp_err.h"
#include "sd_pwr_ctrl_by_on_chip_ldo.h"

/*
 * The card slot and the coprocessor link draw their supply from one regulator channel of the card host.
 * The framework gives a channel that a claim may adjust to a single claim, and each side claims the channel for itself.
 * The link options of the component route each claim and each release through the functions below.
 * The first claim of a channel takes it from the framework, a later claim of the same channel shares its handle, and the last release gives it back.
 */

esp_err_t __real_sd_pwr_ctrl_new_on_chip_ldo(const sd_pwr_ctrl_ldo_config_t *configs, sd_pwr_ctrl_handle_t *ret_hdl);
esp_err_t __real_sd_pwr_ctrl_del_on_chip_ldo(sd_pwr_ctrl_handle_t handle);

/* The lock of the shared claim, which the framework creates at its first use. */
static _lock_t s_lock;
/* The handle of the shared channel, or none before the first claim and after the last release. */
static sd_pwr_ctrl_handle_t s_shared;
/* The channel of the shared handle. */
static int s_channel;
/* The claims that hold the shared handle. */
static unsigned s_holders;

esp_err_t __wrap_sd_pwr_ctrl_new_on_chip_ldo(const sd_pwr_ctrl_ldo_config_t *configs, sd_pwr_ctrl_handle_t *ret_hdl)
{
    if (configs == NULL || ret_hdl == NULL) {
        return __real_sd_pwr_ctrl_new_on_chip_ldo(configs, ret_hdl);
    }
    _lock_acquire(&s_lock);
    if (s_holders != 0 && configs->ldo_chan_id != s_channel) {
        /* No second user shares another channel on this board, so that channel takes a claim of its own. */
        _lock_release(&s_lock);
        return __real_sd_pwr_ctrl_new_on_chip_ldo(configs, ret_hdl);
    }
    esp_err_t claimed = ESP_OK;
    if (s_holders == 0) {
        claimed = __real_sd_pwr_ctrl_new_on_chip_ldo(configs, &s_shared);
        s_channel = configs->ldo_chan_id;
    }
    if (claimed == ESP_OK) {
        s_holders++;
        *ret_hdl = s_shared;
    }
    _lock_release(&s_lock);
    return claimed;
}

esp_err_t __wrap_sd_pwr_ctrl_del_on_chip_ldo(sd_pwr_ctrl_handle_t handle)
{
    _lock_acquire(&s_lock);
    if (s_holders == 0 || handle != s_shared) {
        _lock_release(&s_lock);
        return __real_sd_pwr_ctrl_del_on_chip_ldo(handle);
    }
    s_holders--;
    esp_err_t released = ESP_OK;
    if (s_holders == 0) {
        released = __real_sd_pwr_ctrl_del_on_chip_ldo(s_shared);
        s_shared = NULL;
    }
    _lock_release(&s_lock);
    return released;
}
