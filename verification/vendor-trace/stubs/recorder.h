#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "esp_err.h"

/** Starts a named section of the trace. */
void trace_section(const char *name);

/** Stops and resumes the lines that the stubs write. */
void trace_mute(bool muted);

/** Writes bytes as two hexadecimal digits each, with a space before each one. */
void trace_bytes(const uint8_t *bytes, size_t length);

/** Ends the line of a write and applies a scripted failure. */
esp_err_t trace_write_outcome(void);

/** Ends the line of a read, applies a scripted failure, and otherwise copies the next scripted answer. */
esp_err_t trace_read_outcome(uint8_t *bytes, size_t length);

/** Writes the result of a driver call by name. */
void trace_result(esp_err_t result);

/** Queues the bytes that one later read returns. */
void script_answer(const uint8_t *bytes, size_t length);

/** Makes the next writes fail. */
void script_failed_writes(unsigned count);

/** Makes the next reads fail. */
void script_failed_reads(unsigned count);

/** Stops the program when a scripted answer or failure is left over. */
void script_require_spent(void);
