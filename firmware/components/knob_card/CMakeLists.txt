idf_component_register(SRCS "knob_card.c"
                       INCLUDE_DIRS "include"
                       PRIV_REQUIRES esp_driver_sdmmc sdmmc fatfs)
