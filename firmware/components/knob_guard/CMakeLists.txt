idf_component_register(SRCS "knob_guard.c"
                       INCLUDE_DIRS "include"
                       PRIV_REQUIRES esp_driver_gptimer esp_hw_support esp_timer hal log)

# Framework release 6 moved the system timer header from hal to esp_hal_systimer.
idf_component_optional_requires(PRIVATE esp_hal_systimer)
