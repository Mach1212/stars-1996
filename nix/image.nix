# The server as a container image. The original game is not in it: whoever runs it brings their own.
{
  dockerTools,
  cacert,
  tini,
  server,
  web,
}:

dockerTools.buildLayeredImage {
  name = "ghcr.io/mach1212/stars-1996";
  tag = server.version;
  # A new volume of Docker takes over whose the folder is that it is mounted on.
  fakeRootCommands = ''
    mkdir data
    chown 65532:65532 data
  '';
  config = {
    Entrypoint = [
      "${tini}/bin/tini"
      "--"
      "${server}/bin/stars-server"
    ];
    Env = [
      "LISTEN=0.0.0.0:8080"
      "ORIGINAL_DIR=/original"
      "WEB_DIR=${web}"
      "SSL_CERT_FILE=${cacert}/etc/ssl/certs/ca-bundle.crt"
    ];
    ExposedPorts."8080/tcp" = { };
    User = "65532:65532";
    Labels = {
      "org.opencontainers.image.source" = "https://github.com/Mach1212/stars-1996";
      "org.opencontainers.image.licenses" = "MIT";
      "org.opencontainers.image.version" = server.version;
    };
  };
}
