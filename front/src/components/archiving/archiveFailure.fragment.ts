import { graphql } from '@/generated';

export const ArchiveHostFailureFragment = graphql(/* GraphQL */ `
  fragment ArchiveHostFailure on ArchiveHostFailure {
    hostname
    message
    skipped {
      errorType
      count
      examples {
        path
        message
      }
    }
  }
`);
