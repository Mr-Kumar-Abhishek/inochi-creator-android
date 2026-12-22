# Keep NativeActivity subclass and all JNI methods invoked from Rust
-keep class com.inochi.creator.InochiActivity {
    public void openFilePicker(int, java.lang.String);
    public void saveFilePicker(java.lang.String, java.lang.String, byte[]);
    native void nativeOnFileOpened(int, java.lang.String, byte[]);
    native void nativeOnFileSaved(boolean, java.lang.String);
}

-keepclasseswithmembernames class * {
    native <methods>;
}
