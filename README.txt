Android Desktop project handoff

Android-Desktop/ contains the Rust Windows manager, runtime and installer.
Android-System/ contains the AOSP overlay, Android home app and Rust JNI source.
See the README.md in each directory for build instructions and limitations.

The Windows setup is distributed separately. It does not contain the Android
emulator, an Android system image or Google Play. A complete offline installer
can be assembled locally with components you have rights to redistribute.

The official Android 16 AOSP SDK image is approximately 844 MB compressed.
It does not include Google Play. Review https://developer.android.com/studio/terms
before downloading it.

https://dl.google.com/android/repository/sys-img/android/x86_64-36_r02.zip

Or after reviewing the terms:
  python download-android-image.py --accept-license

The custom AOSP image has not been built or booted. The Windows binaries have
been cross-compiled; Windows runtime behavior remains unverified.
