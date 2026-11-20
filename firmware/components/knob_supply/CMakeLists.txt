idf_component_register(SRCS "knob_supply.c"
                       PRIV_REQUIRES sdmmc)

# Every claim and release of a regulator channel of the card host passes through this component, so the card slot and the coprocessor link share one claim.
# The forced symbols pull the component into each program, and the program links only while the wraps resolve its calls of the framework functions.
foreach(shared sd_pwr_ctrl_new_on_chip_ldo sd_pwr_ctrl_del_on_chip_ldo)
    target_link_libraries(${COMPONENT_LIB} INTERFACE "-Wl,--wrap=${shared}")
    target_link_libraries(${COMPONENT_LIB} INTERFACE "-u __wrap_${shared}")
endforeach()
