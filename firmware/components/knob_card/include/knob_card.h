#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* What the card slot answered to one check. */
typedef enum {
    /* No card answered the bus. */
    KNOB_CARD_SILENT = 0,
    /* A card answered, and its file system doesn't mount. */
    KNOB_CARD_UNFORMATTED = 1,
    /* A mounted card, with its size and its free bytes. */
    KNOB_CARD_READY = 2,
} knob_card_state_t;

typedef struct {
    knob_card_state_t state;
    uint64_t size_bytes;
    uint64_t free_bytes;
} knob_card_answer_t;

/* The wires and the regulator channel of the slot, which the board crate states. */
typedef struct {
    int clock;
    int command;
    int data[4];
    int regulator_channel;
} knob_card_wiring_t;

/*
 * Checks the slot: a mounted card that still answers stays, one that stopped answering leaves,
 * and an empty slot mounts a card that answers.
 * A check waits for the card, so the caller asks for one only when a person asks.
 */
knob_card_answer_t knob_card_check(const knob_card_wiring_t *wiring);

#ifdef __cplusplus
}
#endif
