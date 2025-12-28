fn main() {
    #[cfg(feature = "grpc")]
    {
        let proto_file = "proto/user.proto";

        // Recompile if proto file changes
        println!("cargo:rerun-if-changed={}", proto_file);

        tonic_build::configure()
            .build_server(true)
            .build_client(true)
            .out_dir("src/adapter/grpc/gen")
            .compile_protos(&[proto_file], &["proto"])
            .expect("Failed to compile protos");
    }
}
