# Goldfish includes the emulator board, kernel and vendor configuration.
$(call inherit-product, device/generic/goldfish/64bitonly/product/sdk_phone64_x86_64.mk)

PRODUCT_NAME := windowbridge_x86_64
PRODUCT_DEVICE := emu64x
PRODUCT_ENFORCE_ARTIFACT_PATH_REQUIREMENTS := relaxed
PRODUCT_BRAND := WindowBridge
PRODUCT_MODEL := WindowBridge Android

PRODUCT_PACKAGES += \
    WindowBridgeHome \
    Settings
