idf_component_register(SRCS "knob_usb.c" "usb_descriptors.c"
                       INCLUDE_DIRS "include"
                       PRIV_INCLUDE_DIRS "."
                       REQUIRES esp_hw_support
                       PRIV_REQUIRES tinyusb)

idf_component_get_property(tusb_lib espressif__tinyusb COMPONENT_LIB)
target_include_directories(${tusb_lib} PUBLIC "${CMAKE_CURRENT_LIST_DIR}")
target_link_libraries(${tusb_lib} PRIVATE ${COMPONENT_LIB})

# Framework release 5.5 provides usb_phy through the usb component, and release 6 moved it to esp_hw_support.
idf_component_optional_requires(PRIVATE usb)
