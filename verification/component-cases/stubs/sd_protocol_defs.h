#pragma once

/* The values of the card protocol that the coprocessor component writes, as the framework defines them. */
#define SD_ARG_CMD53_READ (0u << 31)
#define SD_ARG_CMD53_WRITE (1u << 31)
#define SD_ARG_CMD53_BLOCK_MODE (1u << 27)
#define SD_ARG_CMD53_INCREMENT (1u << 26)

#define SD_IO_CCCR_FN_ENABLE 0x02
#define SD_IO_CCCR_INT_ENABLE 0x04
#define SD_IO_CCCR_BUS_WIDTH 0x07
#define CCCR_BUS_WIDTH_ECSI (1u << 5)
#define SD_IO_CCCR_BLKSIZEL 0x10
#define SD_IO_CCCR_BLKSIZEH 0x11
