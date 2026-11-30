/* Runs the link adapter of the vendored coprocessor component on the host with a scripted card. */
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "freertos/task.h"

/* The bit and branch helpers of the framework, which the adapter reaches through other headers. */
#define BIT(n) (1u << (n))
#define unlikely(condition) (condition)

/* The buffers of the adapter that are still allocated, so a case sees a buffer that a failed start keeps. */
static int live;
/* The allocation of the adapter that fails, counted from one, or zero when every allocation succeeds. */
static int failing_allocation;
static int allocations;

static void *counted_calloc(size_t count, size_t size)
{
    void *memory = calloc(count, size);
    if (memory != NULL) {
        live++;
    }
    return memory;
}

static void counted_free(void *memory)
{
    if (memory != NULL) {
        live--;
    }
    free(memory);
}

/* Allocates exactly the requested bytes, so the address sanitizer stops an access past them. */
void *heap_caps_malloc(size_t size, uint32_t caps)
{
    (void)caps;
    allocations++;
    if (allocations == failing_allocation) {
        return NULL;
    }
    void *memory = malloc(size);
    if (memory != NULL) {
        live++;
    }
    return memory;
}

#define calloc counted_calloc
#define free counted_free
#include "ext_sdio_adapter.c"
#undef calloc
#undef free

#define REQUIRE(condition)                                                    \
    do {                                                                      \
        if (!(condition)) {                                                   \
            fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #condition); \
            exit(1);                                                          \
        }                                                                     \
    } while (0)

/* The transfers of a start of the slave link that the card answers: four window reads, two window writes, and the interrupt enable. */
#define LINK_TRANSFERS 12
/* The allocations of that start: a buffer for each window read and write, the register value, and the interrupt enable. */
#define LINK_ALLOCATIONS 8

static sdmmc_card_t card;

/* The transfers that the adapter asked of the card, with the transfer that fails, counted from one. */
static struct {
    int transfers;
    int failing_transfer;
    int window_writes;
    uint8_t sent[8];
} bus;

esp_err_t sdmmc_send_cmd_go_idle_state(sdmmc_card_t *card_in)
{
    (void)card_in;
    return ESP_OK;
}

esp_err_t sdmmc_io_send_op_cond(sdmmc_card_t *card_in, uint32_t ocr, uint32_t *ocrp)
{
    (void)card_in;
    (void)ocr;
    (void)ocrp;
    return ESP_OK;
}

esp_err_t sdmmc_send_cmd_crc_on_off(sdmmc_card_t *card_in, bool crc_enable)
{
    (void)card_in;
    (void)crc_enable;
    return ESP_OK;
}

esp_err_t sdmmc_io_read_byte(sdmmc_card_t *card_in, uint32_t function, uint32_t reg, uint8_t *out_byte)
{
    (void)card_in;
    (void)function;
    (void)reg;
    *out_byte = 0;
    return ESP_OK;
}

esp_err_t sdmmc_io_write_byte(sdmmc_card_t *card_in, uint32_t function, uint32_t reg, uint8_t in_byte,
                              uint8_t *out_byte)
{
    (void)card_in;
    (void)function;
    (void)reg;
    if (out_byte != NULL) {
        *out_byte = in_byte;
    }
    return ESP_OK;
}

esp_err_t sdmmc_io_wait_int(sdmmc_card_t *card_in, TickType_t timeout_ticks)
{
    (void)card_in;
    (void)timeout_ticks;
    return ESP_OK;
}

/* Reads or writes every byte of the buffer, as the transfer of the bus does. */
esp_err_t sdmmc_io_rw_extended(sdmmc_card_t *card_in, int function, uint32_t reg, int arg, void *data, size_t size)
{
    (void)card_in;
    (void)function;
    bus.transfers++;
    if (bus.transfers == bus.failing_transfer) {
        return ESP_FAIL;
    }
    if (((uint32_t)arg & SD_ARG_CMD53_WRITE) == 0) {
        memset(data, 0, size);
        return ESP_OK;
    }
    if (reg == ESP_SDIO_CONFIG_W5) {
        bus.window_writes++;
    }
    memcpy(bus.sent, data, size < sizeof bus.sent ? size : sizeof bus.sent);
    return ESP_OK;
}

void vTaskDelay(TickType_t ticks)
{
    (void)ticks;
}

/* Frees the host of a start that succeeded, so each case starts without one. */
static void reset(void)
{
    if (host != NULL) {
        counted_free(host);
        host = NULL;
    }
    memset(&bus, 0, sizeof bus);
    live = 0;
    allocations = 0;
    failing_allocation = 0;
}

static void a_start_that_the_card_answers_writes_each_register_window_from_a_buffer_that_holds_it(void)
{
    reset();
    REQUIRE(esp_extconn_sdio_init(&card) == ESP_OK);
    REQUIRE(bus.window_writes == 2);
    REQUIRE(bus.transfers == LINK_TRANSFERS);
    REQUIRE(allocations == LINK_ALLOCATIONS);
    REQUIRE(live == 1);
}

static void a_failed_transfer_of_the_slave_link_frees_every_buffer_of_the_start(void)
{
    int failures = 0;
    for (int failing = 1; failing <= LINK_TRANSFERS; failing++) {
        reset();
        bus.failing_transfer = failing;
        if (esp_extconn_sdio_init(&card) != ESP_OK) {
            failures++;
            REQUIRE(host == NULL);
            REQUIRE(live == 0);
        }
    }
    /* The adapter ignores the outcome of both transfers of the interrupt enable alone. */
    REQUIRE(failures == LINK_TRANSFERS - 2);
}

static void a_failed_allocation_of_the_slave_link_frees_every_buffer_of_the_start(void)
{
    for (int failing = 1; failing <= LINK_ALLOCATIONS; failing++) {
        reset();
        failing_allocation = failing;
        REQUIRE(esp_extconn_sdio_init(&card) != ESP_OK);
        REQUIRE(host == NULL);
        REQUIRE(live == 0);
    }
}

#define RUN(name)                         \
    do {                                  \
        name();                           \
        printf("case %s passed\n", #name); \
    } while (0)

int main(void)
{
    RUN(a_start_that_the_card_answers_writes_each_register_window_from_a_buffer_that_holds_it);
    RUN(a_failed_transfer_of_the_slave_link_frees_every_buffer_of_the_start);
    RUN(a_failed_allocation_of_the_slave_link_frees_every_buffer_of_the_start);
    reset();
    return 0;
}
