/* Runs the card component on the host with a scripted supply, slot, and file system. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "knob_card.c"

#define REQUIRE(condition)                                                    \
    do {                                                                      \
        if (!(condition)) {                                                   \
            fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #condition); \
            exit(1);                                                          \
        }                                                                     \
    } while (0)

/* The wires and the regulator channel that the board crate states. */
static const knob_card_wiring_t WIRING = {
    .clock = 43,
    .command = 44,
    .data = {39, 40, 41, 42},
    .regulator_channel = 4,
};

/* The object behind the handle of a granted claim, which the host configuration has to carry. */
static char supply_object;
#define SUPPLY ((sd_pwr_ctrl_handle_t)(void *)&supply_object)

/* The card of a granted mount: 62,333,952 sectors of 512 bytes. */
static sdmmc_card_t card = {.csd = {.capacity = 62333952, .sector_size = 512}};
#define CARD_BYTES 31914983424ull

/* The supply, the slot, and the file system that a case scripts, with what the component asked of them. */
static struct {
    esp_err_t claim;
    int claims;
    int claimed_channel;
    esp_err_t mount;
    int mounts;
    char root[16];
    sdmmc_host_t host;
    sdmmc_slot_config_t slot;
    esp_vfs_fat_mount_config_t config;
    esp_err_t status;
    int statuses;
    esp_err_t info;
    uint64_t free_bytes;
    int unmounts;
} bus;

static void reset(void)
{
    memset(&bus, 0, sizeof bus);
    bus.claim = ESP_OK;
    bus.mount = ESP_OK;
    bus.status = ESP_OK;
    bus.info = ESP_OK;
    bus.free_bytes = 27442315264ull;
    s_supply = NULL;
    s_card = NULL;
}

esp_err_t sd_pwr_ctrl_new_on_chip_ldo(const sd_pwr_ctrl_ldo_config_t *configs, sd_pwr_ctrl_handle_t *ret_drv)
{
    bus.claims++;
    bus.claimed_channel = configs->ldo_chan_id;
    if (bus.claim == ESP_OK) {
        *ret_drv = SUPPLY;
    }
    return bus.claim;
}

esp_err_t esp_vfs_fat_sdmmc_mount(const char *base_path, const sdmmc_host_t *host_config, const void *slot_config,
                                  const esp_vfs_fat_mount_config_t *mount_config, sdmmc_card_t **out_card)
{
    bus.mounts++;
    snprintf(bus.root, sizeof bus.root, "%s", base_path);
    bus.host = *host_config;
    bus.slot = *(const sdmmc_slot_config_t *)slot_config;
    bus.config = *mount_config;
    if (bus.mount == ESP_OK) {
        *out_card = &card;
    }
    return bus.mount;
}

esp_err_t sdmmc_get_status(sdmmc_card_t *checked)
{
    REQUIRE(checked == &card);
    bus.statuses++;
    return bus.status;
}

esp_err_t esp_vfs_fat_info(const char *base_path, uint64_t *out_total_bytes, uint64_t *out_free_bytes)
{
    REQUIRE(strcmp(base_path, "/sdcard") == 0);
    if (bus.info == ESP_OK) {
        *out_total_bytes = CARD_BYTES - 1048576ull;
        *out_free_bytes = bus.free_bytes;
    }
    return bus.info;
}

esp_err_t esp_vfs_fat_sdcard_unmount(const char *base_path, sdmmc_card_t *unmounted)
{
    REQUIRE(strcmp(base_path, "/sdcard") == 0);
    REQUIRE(unmounted == &card);
    bus.unmounts++;
    return ESP_OK;
}

static void a_card_that_answers_mounts_with_the_board_wiring_and_reports_its_size_and_free_bytes(void)
{
    reset();
    knob_card_answer_t answer = knob_card_check(&WIRING);
    REQUIRE(answer.state == KNOB_CARD_READY);
    REQUIRE(answer.size_bytes == CARD_BYTES);
    REQUIRE(answer.free_bytes == 27442315264ull);
    REQUIRE(bus.claims == 1 && bus.claimed_channel == 4);
    REQUIRE(bus.mounts == 1 && strcmp(bus.root, "/sdcard") == 0);
    REQUIRE(bus.host.slot == SDMMC_HOST_SLOT_0);
    REQUIRE(bus.host.max_freq_khz == SDMMC_FREQ_HIGHSPEED);
    REQUIRE(bus.host.pwr_ctrl_handle == SUPPLY);
    REQUIRE(bus.slot.width == 4 && bus.slot.flags == 0);
    REQUIRE(bus.slot.clk == 43 && bus.slot.cmd == 44);
    REQUIRE(bus.slot.d0 == 39 && bus.slot.d1 == 40 && bus.slot.d2 == 41 && bus.slot.d3 == 42);
    REQUIRE(!bus.config.format_if_mount_failed);
    REQUIRE(bus.config.max_files == 5 && bus.config.allocation_unit_size == 65536);
}

static void a_card_without_a_file_system_answers_unformatted_and_mounts_again_at_the_next_check(void)
{
    reset();
    bus.mount = ESP_FAIL;
    REQUIRE(knob_card_check(&WIRING).state == KNOB_CARD_UNFORMATTED);
    REQUIRE(knob_card_check(&WIRING).state == KNOB_CARD_UNFORMATTED);
    REQUIRE(bus.mounts == 2);
    REQUIRE(bus.claims == 1);
    REQUIRE(bus.statuses == 0 && bus.unmounts == 0);
}

static void a_slot_that_gives_no_answer_answers_silent(void)
{
    reset();
    bus.mount = ESP_ERR_TIMEOUT;
    knob_card_answer_t answer = knob_card_check(&WIRING);
    REQUIRE(answer.state == KNOB_CARD_SILENT);
    REQUIRE(answer.size_bytes == 0 && answer.free_bytes == 0);
    bus.mount = ESP_ERR_INVALID_STATE;
    REQUIRE(knob_card_check(&WIRING).state == KNOB_CARD_SILENT);
    REQUIRE(bus.mounts == 2);
}

static void a_mounted_card_that_still_answers_stays_and_reports_its_present_free_bytes(void)
{
    reset();
    REQUIRE(knob_card_check(&WIRING).state == KNOB_CARD_READY);
    bus.free_bytes = 1000000000ull;
    knob_card_answer_t again = knob_card_check(&WIRING);
    REQUIRE(again.state == KNOB_CARD_READY);
    REQUIRE(again.free_bytes == 1000000000ull);
    REQUIRE(bus.mounts == 1 && bus.statuses == 1 && bus.unmounts == 0);
}

static void a_mounted_card_that_stopped_answering_leaves_before_the_next_mount(void)
{
    reset();
    REQUIRE(knob_card_check(&WIRING).state == KNOB_CARD_READY);
    bus.status = ESP_ERR_TIMEOUT;
    bus.mount = ESP_ERR_TIMEOUT;
    REQUIRE(knob_card_check(&WIRING).state == KNOB_CARD_SILENT);
    REQUIRE(bus.unmounts == 1 && bus.mounts == 2);
    bus.mount = ESP_OK;
    REQUIRE(knob_card_check(&WIRING).state == KNOB_CARD_READY);
    REQUIRE(bus.unmounts == 1 && bus.mounts == 3);
}

static void a_supply_that_refuses_its_claim_answers_silent_without_a_mount_and_is_claimed_again(void)
{
    reset();
    bus.claim = ESP_ERR_INVALID_STATE;
    REQUIRE(knob_card_check(&WIRING).state == KNOB_CARD_SILENT);
    REQUIRE(bus.mounts == 0);
    bus.claim = ESP_OK;
    REQUIRE(knob_card_check(&WIRING).state == KNOB_CARD_READY);
    REQUIRE(bus.claims == 2 && bus.mounts == 1);
    REQUIRE(bus.host.pwr_ctrl_handle == SUPPLY);
}

static void a_volume_without_its_information_leaves_and_answers_silent(void)
{
    reset();
    bus.info = ESP_FAIL;
    REQUIRE(knob_card_check(&WIRING).state == KNOB_CARD_SILENT);
    REQUIRE(bus.unmounts == 1);
    bus.info = ESP_OK;
    REQUIRE(knob_card_check(&WIRING).state == KNOB_CARD_READY);
    REQUIRE(bus.mounts == 2 && bus.statuses == 0);
}

#define RUN(name)                         \
    do {                                  \
        name();                           \
        printf("case %s passed\n", #name); \
    } while (0)

int main(void)
{
    RUN(a_card_that_answers_mounts_with_the_board_wiring_and_reports_its_size_and_free_bytes);
    RUN(a_card_without_a_file_system_answers_unformatted_and_mounts_again_at_the_next_check);
    RUN(a_slot_that_gives_no_answer_answers_silent);
    RUN(a_mounted_card_that_still_answers_stays_and_reports_its_present_free_bytes);
    RUN(a_mounted_card_that_stopped_answering_leaves_before_the_next_mount);
    RUN(a_supply_that_refuses_its_claim_answers_silent_without_a_mount_and_is_claimed_again);
    RUN(a_volume_without_its_information_leaves_and_answers_silent);
    return 0;
}
