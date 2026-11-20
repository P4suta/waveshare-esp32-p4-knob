idf_component_register(SRCS "knob_coprocessor.c"
                       PRIV_REQUIRES log)

# The variants take the coprocessor component from the vendored tree or from the component registry under another name.
# Linking whichever of the two the build holds places its library after this one, so the wrapped steps resolve to it.
idf_component_optional_requires(PRIVATE esp-extconn espressif__esp-extconn)

# The boot and the firmware load of each start of the coprocessor pass through this component, so no start runs after one that reached the firmware load.
# The forced symbols pull the component into each program, and the program links only while the wraps resolve the calls of the coprocessor component.
foreach(step esp_extconn_boot esp_extconn_fw_init)
    target_link_libraries(${COMPONENT_LIB} INTERFACE "-Wl,--wrap=${step}")
    target_link_libraries(${COMPONENT_LIB} INTERFACE "-u __wrap_${step}")
endforeach()
