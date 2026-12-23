import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

val repository = rootDir.parentFile
val generatedKotlin = layout.buildDirectory.dir("generated/uniffi")
val rustLibraries = layout.buildDirectory.dir("generated/rustLibraries")

android {
    namespace = "dev.joaodforce.alembrei"
    compileSdk = 36
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "dev.joaodforce.alembrei"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        debug {
            // Lets the test version sit beside a released one.
            applicationIdSuffix = ".debug"
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
    }

    sourceSets["main"].apply {
        java.srcDir(generatedKotlin)
        jniLibs.srcDir(rustLibraries)
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.09.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("net.java.dev.jna:jna:5.19.1@aar")
}

val rustSources = fileTree(repository) {
    include("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "core/**", "bindgen/**", "i18n/**")
}

val buildRust by tasks.registering(Exec::class) {
    description = "Builds the Rust core for every supported processor."
    inputs.files(rustSources)
    outputs.dir(rustLibraries)
    workingDir = repository
    environment("ANDROID_NDK_HOME", android.ndkDirectory.path)
    commandLine(
        "cargo", "ndk",
        "-t", "arm64-v8a", "-t", "armeabi-v7a", "-t", "x86_64",
        "--platform", android.defaultConfig.minSdk.toString(),
        "-o", rustLibraries.get().asFile.path,
        "build", "--release", "--locked", "-p", "alembrei-core",
    )
}

val generateBindings by tasks.registering(Exec::class) {
    description = "Generates the Kotlin code that calls the Rust core."
    inputs.files(rustSources)
    outputs.dir(generatedKotlin)
    workingDir = repository
    commandLine("sh", "scripts/generate-bindings.sh", "kotlin", generatedKotlin.get().asFile.path)
}

tasks.named("preBuild") {
    dependsOn(buildRust, generateBindings)
}
