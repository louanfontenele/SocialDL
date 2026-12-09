{ lib
, rustPlatform
, fetchFromGitHub
}:

rustPlatform.buildRustPackage rec {
  pname = "socialdl";
  version = "0.4.7";

  src = fetchFromGitHub {
    owner = "louanfontenele";
    repo = "SocialDL";
    rev = "v${version}";
    hash = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
  };

  cargoLock = {
    lockFile = ./../../Cargo.lock;
  };

  meta = with lib; {
    description = "Universal local-first social media downloader bridge and CLI";
    homepage = "https://github.com/louanfontenele/SocialDL";
    license = licenses.mit;
    mainProgram = "socialdl";
    platforms = platforms.unix ++ platforms.windows;
  };
}
